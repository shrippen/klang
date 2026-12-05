# The player: what it can do

For agents building a mode or changing playback. Where things live and who may call whom:
`ARCHITECTURE.md`. Keep this file true in every PR that changes what the player offers.

A mode (QML page under `crates/ui/qml/modes`) only talks to `app` (`KlangApp`,
`crates/ui/src/app.rs`). `KlangApp` talks to `klang_player::Player`. Nothing else.

## Play

| Call on `app` | What is heard |
|---|---|
| `play(id)` | That song now, cut. Then songs that sound alike. |
| `playList(idsJson, fade, after)` | The songs in order, the first faded in over `fade` s (0 cuts). `after` is `"next"` (then alike songs) or `"stop"` (the last song plays to its own end, no transition, then silence). `[]` stops. |
| `queueList(idsJson)` | What follows the song playing now; it plays on undisturbed. |
| `fadeTo(id, fade)` | One song faded in; what follows sounds like it. |
| `scene(json, fade)` | A mode's own scene: `[{id, gain, start, once, place: {x, y, z}, strip: {bass, mid, high, highpass, lowpass}}]`, all but `id` optional (a looping, flat voice at full level; pass `gain` explicitly); each song once (the first part counts). Levels glide over `fade` s; a song left out fades out. Call it as often as you like (Wetter: 4×/s); unchanged parts keep singing. Each part may play once (it leaves at its end), sound from a place around the listener (metres, +y ahead, +x right) and through its own strip (dB, Hz). Parts sounding keep playing and move. A part played once stays over while the mode keeps listing it; left out once and listed again, it plays anew. A scene replaces a song `play` or `fadeTo` started: it leaves, the parts begin as sources of their own (from their `start`). |
| `pause()`, `resume()`, `stop()`, `seek(s)` | As named. `ModePage` already has pause/play and volume. |
| `setSetting(key, value)` | One setting (`output.volume`, `mix.mode`, …), saved and handed to the player, which applies at once what changed: volume, sound, loudness, mix, haptics prefs (a new layout, servers, device and cache on the next start). `value` is JSON text: `JSON.stringify(0.8)`, `JSON.stringify("smart")`. |

An id the app has not seen yet is looked up in the library first (blocking). Ids the
library does not know are left out without a word: `play` and `playList` with none left stop the music, `fadeTo` does
nothing.

Between songs the player mixes by itself: gapless, crossfade, or a beat-matched smart mix
(AudioMuse plan or one made here, `mix.mode`). After a list come songs that sound alike
(radio with AudioMuse, shuffle without). The music ends (`status.song` empty) only when
the next song cannot be loaded or the radio has played all neighbours it knows.

## Know what plays

| Property | Content |
|---|---|
| `status` (JSON) | `{song, next: {song, made}, position, length, paused, mixing, layout, voices: [{id, level, heard}], haptik, devices}`. `song` null when idle; `next` null until the next song is chosen; `haptik` null without Intiface; `length` null when unknown; a voice's `level` is the gain it glides to, `heard` how loud it sounds now (after strip, curve and place fall-off; a peak, about 0.25 for a full-scale tone at level 1, released over ~0.3 s; 0 while it is silent); `mixing` 0..1 during a mix, else null. `{}` until the player is open (`ready`). `made.by`: gapless, crossfade (`why`), server, here. |
| `level`, `low`, `mid`, `high` | Loudness 0..~1 as it reaches the ear (device latency compensated). |
| `beats` | +1 on every beat heard. |
| `spectrum` (JSON) | 32 values 0..1, 30 Hz–16 kHz. |
| `trouble` | Last problem in words for the person, also a Navidrome that does not answer or is not set up (every mode shows it). Cleared by `start()` and by a `setSetting` that worked, not when music plays again. |
| `failed` | Which load failed last (`history`, `album`, …), to tell failed from empty. |
| `ready`, `muse`, `busy`, `connection` | Player open; AudioMuse there; what loads; per-server state. |

## Find songs

| Call | Result (property or return) |
|---|---|
| `loadCatalog(n)` | `catalog`: songs with `energy`, `valence`, `bpm` (from AudioMuse scores). |
| `loadSounds(idsJson)` | `catalog`: the same, for exactly the songs named (a JSON array of ids the app has seen, e.g. from `shelf`). |
| `loadShelf(order, n)` | `shelf`: albums with their songs, plays, last played, starred. |
| `loadAlbum(id)` | that album into `shelf`. |
| `loadHistory()` | `history`: hours per year and album, from klang's own listening log. |
| `describe(text, n)` | `described`: songs matching a sentence (AudioMuse CLAP). |
| `nearest(valence, energy, skipJson)` | id of the catalog song nearest a mood point. |
| `nearestMany(valence, energy, count, skipJson)` | JSON array of the `count` nearest ids, nearest first. |
| `byTempo(bpm, skipJson)` | id nearest in tempo (half/double time count). |
| `bridgePath(from, to, steps)` | ids of stepping stones between two songs by sound. |

Loads are asynchronous: watch `busy` and the property. One asked for before `ready` waits and runs when the player opens.

## In Rust (`klang-player`)

`Player::start(song, chooser, Start::Cut|Fade(s))`, `choose(chooser)`,
`scene(Vec<Part>, fade)`, `skip`, `pause`, `resume`, `seek`, `stop`, `set(settings)`;
`events()` (`Playing`, `Next`, `Mixing`, `Failed`, `Idle`, `Trouble`), `levels()`,
`status()`, `library()`, `devices()`, `connect_haptik(url)`.

A **chooser** decides what follows (`Chooser::next(&Context) -> Option<Song>`): `List`
(with `.then(other)`), `Radio` (AudioMuse neighbours), `Path` (towards a goal), `Shuffle`.
A new one goes in `crates/player/src/chooser.rs`.

The **library** (`Player::library()`): `song`, `search`, `random`, `albums`, `album`,
`shelf`, `similar`, `describe`, `path`, `scores`, `catalog`, `history`, `fetch`.

**Sound** (all modes share it, settings page): ReplayGain, EQ, compressor, width,
crossfeed, listen on speakers or headphones (binaural), upmix to 2.1–7.1, limiter. **Haptics**: buttplug.io via Intiface follows
`level`/`beats`.

## When things fail

- A song that cannot be downloaded or played is reported in `trouble` (event `Failed`).
- Each song is downloaded once however many ask (`crates/player/src/cache.rs`).
- A voice whose cached file will not play is fetched again quietly; fresh and still
  unplayable it is reported and left out.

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
- **Look:** `tools/headless.sh` runs the app on its own Xvfb, so shaders render; it takes
  `--shot` and `--perf` (demo builds only). `tools/perf.sh` measures fps and CPU per mode.
  `tools/modes-check.sh` opens every mode and fails, naming the ones that do not load
  (a QML error shows on the page, in the log, and ends `--shot`/`--perf` runs with exit 1).
- Never a visible window, never audible output (`KLANG_DEVICE=alsa:null`).

## The engine's scene

Underneath, the engine plays one **scene** (`klang_engine::Scene`, `Engine::set`): a list
of sources, each a track with an id of its own, a level, a start point, once or looping,
when it begins (now, at a point of another source, some seconds before another's end,
right after it), the curves of mix plans it follows (one leading in, one leading out), its
own **strip** (three EQ bands, high- and low-pass) and its **place**: flat (its own
stereo) or at a point around the listener (metres; the listener faces +y, +x is right),
heard there by distance (falls off beyond 1 m; moves glide) and, as the sound setting
**Listen on** says, by pan between the speakers or binaurally on headphones (an ambisonic
bus of second order, decoded by Steam Audio: also behind and above; only at 44.1 and
48 kHz, above that on speakers). Set a new scene and the engine
gets there: sources it already plays keep playing, new ones begin, the rest glide out.
The player's core (`crates/player/src/core.rs`) turns plays, mixes and scenes into
scenes; each song it places gets a source id of its own (`<song>#<n>`), so a song can
follow itself. Up to 255 sources; one the listener cannot hear (below -60 dB, curves
included) gives up its decoder and only keeps its time, and takes one again when raised.
A few decode threads (`decoders.rs`) feed all decks; a loop's rounds join without a seam.

## Coming (rework, `ARCHITECTURE.md`)

What is still open stands under "Known deviations" in `ARCHITECTURE.md`. Update this
file with each step.
