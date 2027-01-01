# Search and picking songs

## Find songs

| Call | Result (property, then the report `loaded`) |
|---|---|
| `loadCatalog(n)` | `catalog`: songs with `energy`, `valence`, `bpm` (from AudioMuse scores). `energy` and `valence` are ranks (0 lowest, 1 highest) within what this load brought. |
| `loadCatalogWith(n, id)` | `catalog`: the same with the song `id` (one the app has seen) among them, ranked with them; left out if AudioMuse does not know it. |
| `loadSounds(idsJson)` | `catalog`: the same, for exactly the songs named (a JSON array of ids the app has seen, e.g. from `shelf`); their ranks are among these songs only, so compare songs within one load. |
| `find(text, n)` | `found`: `{songs, albums, artists}` for what was typed, up to `n` of each, best first; albums as in `albums`, an artist is `{id, name, count, cover, starred, rating}`. Ask at every letter: only the last one asked fills `found`. klang searches itself (below, "Its own search"), so typos and half words are found. |
| `describe(text, n)` | `described`: songs matching a sentence (AudioMuse CLAP). |
| `loadWay(fromWhat, from, toWhat, to, count, by)` | `way`: `{songs, same}`, up to `count` songs from one end to the other, both among them. An end is `"song"`, `"album"` or `"artist"` and its id; an album or artist stands there with its most played song (of an artist: of the 24 most played albums). `by` `"audiomuse"` (any other word too): the way is AudioMuse-AI's `find_path` (an instance without it gets klang's own greedy walk). `by` `"navidrome"`: Navidrome's `findSonicPath` (OpenSubsonic `sonicSimilarity`, from a plugin; klang cannot tell which: navidrome-musicgraph goes by listening habits, AudioMuse's plugin by sound), given up after 25 s. Either may be shorter than `count`; the first and last song are the ends asked for, also where AudioMuse-AI keeps their copies under one id, and no title of an artist comes twice in a row between them. `songs` empty: there is no way (AudioMuse does not know a song, or the server knows none), or, with `same`, both ends are one song (also two copies of one recording). Kind `way`, only the last one asked fills it. By `"navidrome"` two failures have words of their own: the plugin turned off since the connect, and the plugin failing (Navidrome itself says only "Internal Server Error"). Checked against the real plugin by `KLANG_NAVIDROME_PLUGIN=<musicgraph.ndp> tools/navidrome.sh way` (Navidrome 0.66). |
| (`MixPage.qml`) | "Mischung": the way in is the first row of the start under "Suchen" or "Mischung" in the palette, both only with AudioMuse (`muse`) or where Navidrome finds ways itself: `serverWays` in `connection`, true if `getOpenSubsonicExtensions` lists `sonicSimilarity` (asked after each connect's checks, told after them; the demo has it). There "Weg suchen mit" chooses "AudioMuse" (default; off without it) or "Navidrome" (`by`); not kept; a sentence under it says what the chosen one gives. "Von" and "Nach" (`MixEnd.qml`: a field that finds artists, albums and songs; Enter takes the first hit, arrows walk them), length 10, 20 or 40, "Weg suchen". The way is listed before it plays: songs can be taken out; "Abspielen" is `playFrom` (so undoable, and `mix.mode` transitions as for any list; it plays on after it), "Als Playlist sichern", "Ändern". Escape and back lead out. Test: `tst_mix.qml`. |
| `nearest(valence, energy, skipJson)` | id of the catalog song nearest a mood point. |
| `nearestMany(valence, energy, bpm, count, skipJson)` | JSON array of `{id, dist}` for the `count` nearest songs, nearest first. `bpm` 0 judges by mood and energy only; above 0 tempo counts too: a song's gap is the octaves it lies from `bpm` (half and double time match, 0 to 0.5), joined to the mood distance like a third axis of weight 1 (`catalog::Tempo`). A song with unknown tempo has no gap. |
| `byTempo(bpm, skipJson)` | id nearest in tempo (half/double time count). |
| `bridgePath(from, to, steps)` | ids of stepping stones between two songs by sound. |
| `fillPlan(seconds, arcJson)` | JSON `[{id, at, len, cut}]`: catalog songs whose lengths add up to `seconds`, laid along an energy arc (`arcJson`: wanted energies 0..1, evenly spaced over the span, interpolated). Each song once, nearest the arc first (mood near the middle breaks ties); a song that fits the time left wins, only if none does the last is `cut` to the time. Songs under 60 s or of unknown length are no candidates; under 45 s left, the plan ends. Fewer songs than time: it ends early. Plays nothing: hand the ids to `playList(ids, fade, "stop")`, and call `stop()` at `seconds` when the last is `cut`. Needs a loaded catalog. |

### Its own search

klang keeps the names of all artists, albums and songs and searches them itself
(`crates/player/src/find.rs`, `namelist.rs`). Every typed word must fit a word of the title,
artist or album (albums: name, artist; artists: name), in any order: exact before start of a
word before part of it (from 3 letters) before a typo (up to 3 letters none, 4 to 7 one, from 8
two; a swap is one). Umlauts and accents count as typed or not (`fuer`, `fur`, `für`);
apostrophes do not count. A whole name typed stands first. At most 8 words.

- The server's search is asked too; what it finds beyond the list (new songs) comes along,
  ranked the same way, none twice. What it found by other means than a name stands behind the
  fitting names and before klang's guesses at a typo. One answer holds both: with own hits it
  waits for the server 1.5 s at most. Without a list the server's search alone.
- Server known to be away (its check failed): it is not asked, the own hits come at once.
  Without any the search fails with the reason `trouble` gave, waits, and reports a second time
  once a server is there, as every load does; a newer search takes its place.
- The list is fetched from the server in the background (`search3` for nothing, 500 at a
  time, one after the other), 10 s after the player opened at the earliest, and anew when it is
  a day old or the server holds another number of songs (`count` of `getScanStatus`, not while
  it scans), looked at every hour. A page that fails is asked three more times (after 2, 10 and
  30 s); then the next look is 5 minutes away, doubled with each further failure up to an
  hour. A refused sign-in is not tried again: nothing more is asked until the next hourly look.
  The list is kept as `names-1.yaml` in the cache (at most 256 MB; a damaged or larger file is
  dropped) and used at once at the next start. It belongs to server and user; another one never
  sees it.
- Hearts are asked for at every look (`getStarred2`) and lie over the list, so those given or
  taken elsewhere count. Stars and play counts heard since the list was fetched lie over it only
  while `klangd` runs: after a restart they are the list's until it is fetched again. A song
  deleted at the server stays findable until then too.
- `Library::search_own` searches the list alone.
- 200 000 songs: about 110 MB on disk and 125 MB in `klangd`; a letter typed takes about 10 ms.
  Test: `find/tests.rs`, `library/find_tests.rs`, `keep/formats.rs` (the file); measuring:
  `namelist/tests.rs` (`--ignored`).
