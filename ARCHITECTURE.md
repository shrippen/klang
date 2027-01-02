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
| `crates/dsp` | Pure signal maths (EQ, limiter, upmix, analysis, mix curves, the panner, the synthesized ambiences of the modes, the fixed sounds of Klangzauber): no I/O, no threads, no clock. Its value types (plan, way back, levels, sound settings, layout) are the vocabulary every crate shares. |
| `crates/engine` | Says which output is open, behind the default device by asking the sound server (`pactl`). Plays one **scene**: a list of sources, each with its own id (not the track's), gain, speed, effects strip, place (flat or at a position), begin (now, at a time, after another source ends), automation curves and a way back to its own tempo. `set(scene)` reconciles by source id. Opens the output through the sound server or, asked to, one card alone (`Sharing::Exclusive`). The only place in the engine that speaks D-Bus is `reserve.rs`, the only one that loads a system library at run time (libfdk-aac, for HE-AAC) is `fdk.rs`. A source is a file, a file still being written, or an endless stream someone fills (`Stream`). Knows nothing of songs, servers or modes. Another tempo at the same pitch is `tempo.rs`: one stretcher behind the stage for the tempo control (the stage goes on in the sources' own seconds), and one per song a plan bends, between its deck and its filters (`stage/bend.rs`). A pause fades what goes into the chain where its tail rings (Klangzauber). |
| `crates/navidrome` | Subsonic client: songs, albums, files, scrobbles. `client/native.rs`: Navidrome's own API with its sign-in, for the rules of smart playlists (`rules.rs`) and the plays the server counted (`native/listens.rs`). |
| `crates/audiomuse` | AudioMuse-AI client: similar songs, text search, paths, scores, server mix plans. |
| `crates/radiobrowser` | The internet radios of the world (Radio Browser): fetches the whole list, puts it into places with the town names it ships (`data/`, made by `tools/radio-places.py`), searches it. Sends nothing about the person; keeps no file. |
| `crates/opra` | OPRA's headphone equalizer profiles: fetches the one file of all of them and reads it into headphones with profiles as klang's equalizer takes them. Sends nothing about the person; keeps no file, searches nothing. Only the player uses it. |
| `crates/http` | How a server is asked: address check, time limits, redirects (only to the same host and port; from http to https on that host the port may change). A public stream has a call of its own that follows anywhere over http or https and carries no token and no password on. For addresses anyone may have written (`Reach::Outside`) nothing leads into the person's own network, also not by DNS, a redirect or IPv6 (`reach.rs`); no proxy is used there. Knows no server and no answer's meaning. |
| `crates/presets` | Fetches the Milkdrop preset collection into a folder of its own, whole or not at all; refuses an archive that wants out of its folder, holds links, brings too much or another content than the pinned one; never replaces or removes anything but its own temporary folder. Knows no player, service or Qt. |
| `crates/live` | Receives a radio station: `.m3u`/`.pls`, ICY titles, reconnects with growing waits; bytes, titles and state go to a `Sink`. Knows no player, engine or server. |
| `crates/smartmix` | Plans a beat-matched transition from the analysed ends of two tracks, and finds the bars of a whole one. Pure. |
| `crates/haptik` | Drives buttplug.io devices through Intiface Central, following the levels. |
| `crates/milkdrop` | Milkdrop presets: finds them in folders, chooses one (by energy, without repeating; how restless a preset looks is known only of measured collections, from `known.bin`, which `examples/measure.rs` writes; those measured to stand still are not chosen on their own), says when to change, and draws it with `lactea` into a view it is given; says afterwards, without waiting, whether such a picture shows anything (`glance.rs`). Knows no song, server or Qt, and not `klang-buehne`: device, queue, samples, times and numbers from 0 to 1 come in. |
| `crates/head` | Follows how the listener's head is turned: a source says how it stands (`Sensor`; today the webcam, with MediaPipe's face models in `models/`), `follow.rs` makes of it what is heard (front, noise, delay, a head out of sight). |
| `crates/player` | Decides what is heard: settings, library, what comes next (the stations too, `station.rs`), the transition, scrobbles (also those told later), haptics, the sound for each output device, the tape of an internet radio (`tape.rs`); puts together what was heard (history, looking back). The only crate that knows servers and engine together. Passwords and tokens only in the system's key store, through `secrets.rs`, and never in the log: a program that holds the player starts it with `logging.rs`. A file only its owner may read is written by `write_private` (`settings/file.rs`), by the service too. |
| `crates/wire` | What window and service say to each other: requests, replies, updates, and their framing on a Unix socket, and the outbox of messages that wait to be read (both ends use it). No player, no Qt. |
| `crates/daemon` | `klangd`, the service, a program of its own: holds the one player and serves one window at a time on its socket (`listen.rs`: one instance; `host.rs`: which window, when it ends; `program.rs`: whether a new build replaced it; `note.rs`: what it leaves the next one), keeps playing without it. Its `core` turns requests into player commands and what happens into updates. Design and steps: `docs/SERVICE.md`. |
| `crates/ui/src` | The window, the program `klang`. `KlangApp`: the service as one object for QML (commands in, JSON properties out). Finds or starts `klangd` (`app/wired.rs`); keeps no player state of its own. |
| `crates/daemon/src/mpris.rs` | klang on the session bus (MPRIS): media keys and Plasma's media controls read what plays and ask for the commands QML also has. Knows D-Bus, not the player; `core/remote.rs` joins the two. |
| `crates/daemon/src/panel.rs` | The symbol in the panel with its menu (StatusNotifierItem, `ksni`): shows what plays and asks for what MPRIS asks for. Knows D-Bus, not the player; `core/remote.rs` joins the two. |
| `crates/daemon/src/notify.rs` | A desktop notification (`org.freedesktop.Notifications`): a new song, or that klang plays on without a window. Knows D-Bus, not the player; `core/herald.rs` decides and joins the two. |
| `crates/daemon/src/awake.rs` | Holds the screen saver and dimming away (`org.freedesktop.ScreenSaver`). Knows D-Bus, not the player; `core/vigil.rs` decides (the window's full screen open and music playing) and joins the two. |
| `crates/daemon/src/icons.rs`, `icons/` | klang's own icons for the panel, written into the cache folder at `klangd`'s start. |
| `crates/daemon/src/lang.rs` | German or English for the texts `klangd` shows itself (panel, notices). |
| `crates/ui/src/offline.rs`, `offline.cpp` | QML loads nothing over the network: texts and pictures come from the service, pictures as files. |
| `crates/buehne` | The stage, klang's 3D engine (Rust, wgpu on Vulkan): draws a **scene** the way it sounds, for one eye or two. Knows scenes, light, cameras and values from 0 to 1; no songs, no player, no Qt. A scene names what it wants (things, models, swarms, clouds, water, land with plants, air that sun and lamps light with layers of mist in it, close-up grains, pictures, lamps) and says in its own WGSL what they are made of; the passes draw it. Around that: values from the sound (`sound`), pointing and taking by mouse or hand (`pick`, `hands`), and what keeps the frame rate (`quality`). Every scene is developed the same way (`shaders/after.wgsl`): its light into ACEScg, AgX with one look, then the display's colours and curve, the only step that knows the display. `route` plans a way from a song's course (pure). `ride` holds the train ride: the track, the carriage (`carriage/`: window, table, room) and one file per world, and in `alps/` the ride through a land of its own on the way `route` plans. `globe` is the night globe of the radios: places with a count, the time, an eye and a chosen place come in, it says which place is at a point; its map (Natural Earth, `data/globe`, made by `tools/globe-map.py`) is shipped with it. |
| `crates/ui/src/{vulkan_item.{h,cpp},stage.{rs,cpp},stage/}` (the stage's item) | Puts a picture into the window: Qt's Vulkan device in, a texture out. `VulkanItem` meets the window and rests unseen; `stage/made.rs` makes the engine and makes it again where the card was lost, `stage/target.rs` is its texture, `stage/theatre.rs` shows a `Show` on the stage. The C++ here is this, `offline.cpp`, `exposure.cpp` (whether a window is seen, for QML through `WindowSeen.qml`), `train_ride.cpp`, `globe_item.cpp` and `milkdrop_item.cpp`. |
| `crates/ui/src/{atlas.rs,atlas/,globe_item.{h,cpp},stage/globe.rs}` (the globe's item) | The night globe in the window: the places QML tells become a `buehne::globe` on a thread of the pool, the names are painted by Qt, drag, zoom and flight move the eye (`atlas/motion.rs`), and it says which place is at a point. Knows places, no songs or stations. |
| `crates/ui/src/{train_ride.{h,cpp},stage/train.rs,journey.rs,pictures.rs,worlds.rs}` (the train ride's item) | `TrainRide`, a `VulkanItem`: words turned into what the ride understands (a song into a world), its signs and cover. |
| `crates/ui/src/{milkdrop_item.{h,cpp},stage/milk.rs,stage/dance.rs}` (Milkdrop's item) | `MilkdropItem`, a `VulkanItem`: all items of a window show one picture: while one plays the largest leads, all paused whichever is drawn moves it on for all; an item of another window is given the leader's preset (`follow`). `dance.rs` says which preset and when, and lets a paused picture come to rest; it knows no card and no Qt. `preset_folder.{h,cpp}` with `stage/folder.rs` counts a folder's presets for the settings. In QML `MilkdropState` holds what both windows share; only `MilkdropStage.qml` and `PresetCount.qml` import the items. |
| `crates/ui/src/icons.rs` | Where the desktop names no icon theme to fall back on, Qt looks in Breeze. |
| `crates/ui/qml` | The shell: `App.qml` (holds `KlangApp`; `Windows.qml` its windows: the big one, `Main.qml`, the miniplayer, `MiniPlayer.qml` in `MiniWindow.qml`, on Wayland `MiniCorner.qml`, or both), the way from page to page (`ShellWindow`), the everyday player (`PlayerPage`: one card with the tabs `NowTab`, `SearchTab`, `AlbumsTab`, `StationsTab` with its `StationDial`, `ModesTab`; drawn wide, `NowTab` beside the others, with the song's `Booklet` opening in the side card), `PlaylistView`, `LookBack` (the listening statistics), `MagicPopup` (Klangzauber), `OwnTheme` (the style "Own": the `theme` setting and `CoverAccent` into Kante), `ModePage` with its `ModeBar`, `LoadState`, `Cover`, settings page. Shared with the modes, by subject: `time.js` (how a time is written), `range.js`, `colors.js`, `songs.js`. Uses Kante as it is. |
| `crates/ui/src/memory.rs` | Where the window remembers things: a mode keeps them in a QML `Settings` with `location: app.memoryFile` and its id as `category`, all in `window.conf` beside `settings.yaml` (the demo: `window-demo.conf`). |
| `crates/ui/qml/modes`, `shaders` | One page per mode and its shaders; what several modes share lies beside them (`labels.js`: a free spot for each song title). A mode may leave Kante (`agent.md`). |
| `crates/ui/qml/Kante` | Synced copy of Kante (`tools/sync-kante.sh`). Never edited here. |
| `crates/cli` | Command line front end for trying player and engine: the program `klang-cli`, in no package. |
| `demo/`, `crates/player/src/demo` | The made-up library for screenshots and tests, only with the feature `demo`. |
| `skizzen/`, `tools/` | Finished HTML sketches of the modes and trials that answer one question (`bild-aus-rust`), none of them built with klang; scripts for sync, checks, measuring and a local Navidrome. |

## Layers

```text
 modes, shell (QML)        talk only to KlangApp
        │
 KlangApp (ui/src)         the window's process `klang`; ends with it
        │  klang-wire: a Unix socket, one ordered stream each way
 klangd (daemon)           the service's process: core, MPRIS, notifications, symbol
        │                  klang-cli stands beside it, under the same rule
 klang-player   API:   start / choose / scene, events, status, levels
   runner:      one thread, a bounded job pool, the clock; carries out effects
   core:        step(input) -> effects. Wanted + facts -> scene + job requests. Pure.
   Library:     cache and history over one Source trait (servers, demo)
        │            ├── klang-navidrome, klang-audiomuse   (only behind Library)
        │            │     └── klang-http   (both ask their server through it)
        │            ├── klang-radiobrowser   (only behind Library; asks through klang-http)
        │            ├── klang-opra   (only behind Library; asks through klang-http)
        │            ├── klang-live ── klang-http
        │            ├── klang-presets ── klang-http
        │            ├── klang-smartmix
        │            ├── klang-haptik
        │            └── klang-head   (its thread tells the engine the head)
 klang-engine   handle: set(scene), events, status, levels
   shell:       output device and pace; `Engine::offline` has neither
   reserve:     asks the session bus for a card before it is opened alone
   mixer core:  render(frames): sources -> flat stereo bus + spatial bus -> chain;
                the ears (binaural) join the chain after width and crossfeed;
                there a followed head gets the flat mix from speakers in the room
   decode pool: files to frames (a stream: a thread of its own); up to 255 sources, the inaudible ones virtual
   spatial:     the one seam to audionimbus (Steam Audio): binaural, ambisonics
   tempo:       between stage and chain, only off 100 %; in the stage, per song a plan
               bends, between deck and filters; alone names Signalsmith Stretch
        │
 klang-dsp      vocabulary of all crates; depends on none of them

 modes (QML) ──► the stage's item (ui/src) ──► klang-buehne   beside the column above
   klang-buehne:  scene (ride, …) ─► stage ─► passes ─► gpu

 the stage's item (ui/src) ──► klang-milkdrop ──► lactea
   klang-milkdrop:  shelf, pick, turn (pure) · show ─► the caller's device
```

- Each layer talks only to the one directly below. QML never reaches past `KlangApp`;
  `KlangApp` never names the player; the service and the CLI never name a server client, the
  engine or the haptics.
- `KlangApp` and the stage's item are all QML may talk to. The two do not know each other: a
  mode hands the sound's values from one to the other.
- Only `crates/ui` uses `klang-buehne`, which uses no other crate of klang. Its core never
  names a scene; a scene never names a pass; only `gpu.rs` holds raw Vulkan handles.
- Only `crates/ui` uses `klang-milkdrop`. The stage and Milkdrop never name each other; what
  both need of Qt's window lies in `VulkanItem`, `stage/made.rs` and `stage/target.rs`.
- Whoever shows the stage gives it cameras, targets and the time: a window one of each, a
  headset two. The stage never asks for a window.
- klang draws with Vulkan where a card has it, else with OpenGL as before; a mode with a
  stage then shows its page without one.
- What must go on without a window lives in the service. The service never waits for the window.
- Passwords and tokens cross only the socket, never the session bus.
- The service sees the library only as the player hands it out; it never builds one.
- The player re-exports the value types a mode needs (song, album, levels, devices),
  never a whole crate.
- Server clients, radiobrowser, opra, smartmix, haptik, head and live know neither each other, nor
  engine, nor player.
- Only the player uses `klang-live` (its `on_air.rs`); it asks through `klang-http`.
- Only the player uses `klang-presets` (its `presets.rs`); it needs no open player.
- Only the two server clients, radiobrowser, `klang-opra`, `klang-live` and `klang-presets` use
  `klang-http`; only it names `ureq`.
- The player asks Radio Browser and OPRA only with the yes to each in the settings.
- Any crate may use `klang-dsp` types. That is the one allowed skip.
- The mixer core never touches device, clock, file or lock, and does not allocate while
  rendering. Only the engine's shell knows the device; only the decode pool reads files.
- The player's core has no thread, clock or I/O: time and results come in as input,
  everything it wants done goes out as effects. A smart mix is automation on two sources.
- Only `engine/src/fdk.rs` names `libloading` and libfdk-aac.
- Only `engine/src/spatial` names audionimbus.
- Only `engine/src/tempo.rs` names signalsmith-stretch.
- In the engine only `reserve.rs` names zbus.
- Demo code is reachable only with the feature `demo`.

## Where new things go

| Change | Touch |
|---|---|
| A new mode | `crates/ui/qml/modes/<Name>.qml` (a `ModePage`) and one line in `crates/ui/qml/modes/modes.yaml` (id, file, names, `opens`: what is heard as it opens, `docs/player/modes.md`); the build, `Main.qml`, `tools/perf.sh` and `tools/modes-check.sh` read that file. Its ambience: a recipe in `crates/dsp/src/ambience`. Data it lacks: a command or property on `KlangApp` (`crates/ui/src/app.rs`, its slot in `app/state.rs`; a loader in the topic's file in `core/`, `views.rs`, all in `crates/daemon/src`; a scene's part: `core/scene.rs`). Loading, empty and failed: `LoadState`, never a copy. The headphones line of a spatial mode: `EarsHint`, never a copy. |
| A new kind of load | In `crates/wire`: its row in the table of kinds (`word.rs`), its property, its variant of `Load` or of one of its groups (`message.rs`). In the core (`crates/daemon/src/core`): one constructor in `brought.rs`, its loader in the topic's file there (`albums.rs`, `playlists.rs`, `search.rs`, `history.rs`, `sounds.rs`, …), called from `service.rs`; its message in `wire/src/tests/messages.rs`, its variant in `variants.rs` beside it, its line in `wire/fixtures/protocol-<PROTOCOL>.yaml`; a line in the table of `daemon/src/service/tests/loads.rs`. In the window: the command and property on `KlangApp` (`app.rs`, `app/loads.rs`, `app/updates.rs`; a property's slot and first value: `app/state.rs`), both also in `qml/tests/FakeApp.qml`. |
| A change to internet radio | What it means for the queue and what plays: `crates/player/src/core/live.rs`. Receiving it: `crates/player/src/on_air.rs` (over `klang-live`). In the service: `core/on_air.rs`, the list of the world's radios (Radio Browser) `core/places.rs`; how it is told: `views.rs`, `core/remote.rs`, `core/herald.rs`, `core/handover.rs`. The demo's made-up broadcast: `demo/broadcast.rs`. In the window: `qml/RadioList.qml`, `AirLine.qml`, `LeaveLiveButton.qml`, `RadioNotice.qml`, words in `radio.js`; what counts as running music: `comingqueue.js`. |
| How something typed is found | The matching and ranking `crates/player/src/find.rs` (pure); the kept names, their fetch and the merge with the server's hits `namelist.rs`; both behind `Library::search`. Folding of text is `klang-radiobrowser`'s, shared. |
| A change to the queue | Its data `crates/player/src/core/queue.rs`, what it means for what plays `core/order.rs`, for what comes next `core/next.rs`, queues laid aside `core/begun.rs`, the DJ's guests `core/dj.rs`, how it is kept over a restart `keep.rs`. The queue on the server: what is news and worth a save `serverqueue.rs`, the talking `runner/sync.rs`. |
| A new chooser (what comes after the queue) | `crates/player/src/chooser.rs`, exported in the player's `lib.rs`. Picking by sound (energy, mood, tempo): `catalog.rs`. |
| A new DSP effect | `crates/dsp/src/<effect>.rs`, its place in `chain.rs`, its values in `dsp/src/settings.rs`. Per source: also the effects strip of the scene. |
| A new source property (place, automation) | The scene type in `crates/engine`, the mixer core that applies it, the maths in `crates/dsp`. The player passes it through `Player::scene`; its core changes only if the player must decide it. |
| A new server or library feature | The client (`crates/navidrome` or `crates/audiomuse`, with a fixture), then the `Source` trait and both implementations (`player/src/source.rs`, `player/src/demo/source.rs`), and `Library` if every caller needs it. |
| A new station | Its variant, id, count and pool in `crates/player/src/station.rs` (a new group: also its `kind` in `crates/daemon/src/views.rs` and `GROUPS` in `qml/stations.js`), its names and line in `qml/stations.js`. |
| A new source for the head (headphones with sensors, a headset, opentrack) | `crates/head`: an entry of `Source`, a module with its `Sensor`. Nothing after it changes; the settings then need a choice (`HeadSection.qml`). |
| A new setting | `crates/player/src/settings.rs` (the YAML file; names in klang's files are English, small letters, digits and `-`), what the player does with a change in `runner.rs` (`Runner::settings`) or `core.rs` (`Tuning`), and a row in `SettingsPage.qml`. |
| What was heard (the listening history day by day, looking back) | What Navidrome counted: `crates/navidrome/src/client`, read and put together in `crates/player/src/library/plays.rs` and `library/diary.rs`; the sums `player/src/lookback.rs`, a day `diary.rs`. klang's own log: `history.rs`. |
| Telling the server what was played | When and in which order: `crates/player/src/core/outbox.rs`; the sending `runner/outbox.rs`; the kept list `library/unsent.rs`. What plays now: `runner/report.rs`. |
| Sound for each output device | Whose sound it is and when it changes: `crates/player/src/core/device.rs`; the devices heard of `runner/device.rs`; its values in `settings.rs`. |
| A new shader | `crates/ui/qml/shaders/<mode>-<what>.frag`; the build compiles every `.frag` and `.vert` of the folder. Hashes and value noise: `#include "noise.glsl"` (not compiled on its own), never a copy. |
| A new world of the train ride | `crates/buehne/src/ride/<world>.rs` (things, mood, lamps, mists), `crates/buehne/shaders/<world>.wgsl` (what `ride.wgsl` lists), its `Kind` in `ride/world.rs`, its file in `ride/shader.rs`, its case in `ride/mod.rs`, its surfaces (a `Look` in `ride/build.rs`, its case in `material()` of `ride.wgsl`), what it shares with its Rust file as constants in `ride/shader.rs`, its row in the table that gives songs their world (`crates/ui/src/worlds.rs`), its name in `worlds` of `crates/ui/qml/modes/LinieRide.qml`, its line in `worlds!` of `crates/buehne/tests/sound.rs` (whether it shows the sound; a test tells if it is missing). |
| A ride through a land of its own (the alps: `ride/alps`) | A module under `crates/buehne/src/ride/` that implements `Scene` on the way `route` plans: its land (`Land::roaming`), what is built along the way, and its WGSL in `shaders`; the carriage and `shaders/aboard.wgsl` are shared with the ride. |
| A scene with mist | `Scene::air` (metres it reaches) and `Setting::air` (`crates/buehne/src/air.rs`: layers, wind, a room kept out); the scene counts the drift by its own clock. No shader code; stuff of its own through `breath` (`shaders/airlight.wgsl`). The noise clouds and air share: `src/pass/knead.rs`. |
| A new scene for another mode | A module of `crates/buehne` that implements `Scene`; the core stays as it is. In the window (`crates/ui/src`): a `VulkanItem` with its `Show` and its `Slot` (as `train_ride.cpp` and `stage/train.rs`), registered in `stage.cpp`, its slot emptied by `klang_stage_forget`. |
| A thing of a scene that never moves and should not float | Its mesh through `crates/buehne/src/open.rs` once, when it is built; `ride/carriage.rs` shows how. |
| A new kind of thing every scene can have (like clouds or water) | Its description in `crates/buehne/src/<kind>.rs` or `scene.rs`, a method of `Scene` that is empty by default, a pass in `src/pass`, entered in `src/pass/painter.rs` (made, refined, prepared, drawn, released), its WGSL in `shaders`, listed in `parts` of `painter.rs`, what a weak card leaves out in `quality.rs`, a test file. A scene without it pays nothing. |
| A new Kante component | The Kante repo, then `tools/sync-kante.sh`. What only one mode needs stays in `qml/modes`. |
| A new file klang writes and reads, or a new field in one | Its example in `fixtures/<version>/` of the crate that writes it and its test: `crates/player/src/keep/formats.rs`, `crates/daemon/src/note/tests.rs`, `crates/ui/src/memory/tests.rs`, `crates/ui/qml/tests/tst_memory_kept.qml` (what to do is said there). |
| A test of playback behaviour | What the player decides: a test of its core (inputs in, effects out). What is heard: an offline engine test (render frames, check samples). The whole path: `crates/player/tests/scenes.rs` on the demo library. |
| A test of a shell piece or a mode (QML) | `crates/ui/qml/tests/tst_<piece>.qml`, or for a mode `tst_modes_<group>.qml` with `ModeCase` (loads the real mode file); both against the fake app `FakeApp.qml`. Run with `tools/qml-test.sh`. |
| A new CLI command | `crates/cli/src/main.rs`, through `klang-player` only. |

## Known deviations

No PR changes the engine's render path and the player's runner together.

- Opening a deck (a source begins, a loop's next round, a virtual source heard again)
  allocates its ring on the render thread; offline, decks decode inside the mixer core.
- On headphones Steam Audio's decoder runs in the mixer core once per block; that it
  allocates and locks nothing there is shown for the Rust side only, not inside its C
  library (`engine/src/spatial/binaural.rs`).
