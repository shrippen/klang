# Queue and DJ

| Call on `app` | What is heard |
|---|---|
| `queueAdd(idsJson, spot)`, `queueMove(key, before)`, `queueRemove(key)`, `queueClear()` | Change the queue while the song plays on. `spot`: `"next"` or `"end"`; `before`: the key it goes in front of, below 0 the end. The song playing cannot be removed; clearing takes out what is still to come. Songs added with `"next"` are marked: a new one goes after the block of marked songs still to come (the first run of them after the song playing), so several keep the order they came in. A mark goes when the song plays, when a move takes it out of the block (or splits the block), and with a new list; going back keeps it (songs heard before then come again ahead of the block, under no heading). Kept over a restart. |
| `shuffle()` | Puts the songs still to come in random order (Fisher–Yates, seeded from the clock). The song playing and the "Als Nächstes" block stay where they are; a next song already picked makes way for the new one. |
| `repeat(mode)` | `"off"`, `"one"` (the song is lined up behind itself like any next song (same transition); a skip still goes on to the next entry; the sleep timer's song end wins and pauses) or `"all"` (after the last entry the queue goes on at its first, not the chooser). If the song's copy cannot be fetched (with `"one"`, or `"all"` on a one-song queue), the repeat turns off and what follows comes; the failure is reported. Kept over a restart with the queue. `status.repeat` is the mode. `NowTab` has both buttons beside the playback controls (repeat goes off, all, one). |

There is one **queue**: every play command but `scene` fills it (`play`, `fadeTo`: one song;
`playList`, `playFrom`: the list; `queueList`: in place of what was still to come). A scene
leaves it as it is. Once it is played to its end, the songs that sound alike join it one by one
as they begin. A song that cannot be fetched or played is marked `broken` and passed over until
the person jumps to it or plays it anew; after a few in a row the player waits for the song
playing to end and tries once more.
Its rows are moved by their handle (`NowTab`); moving them by keys needs Kirigami 6.33.

**The DJ** (two settings: how often, `dj`: `"off"` (default), `"rare"`, `"sometimes"`,
`"often"` = every 6th, 4th, 2nd song; which one, `dj-mode`). It puts songs of its choosing,
guests, into a queue the person put on (`playFrom` with `"welcome"`) or added up from nothing
(`queueAdd`); not into radio, station, mix, mode or `playList` queues, nor into a queue kept by
an older klang. As a song starts and a guest is due, it asks for songs to go behind the next one
and puts them there: one visit ahead at a time. The question runs on a thread of its own, one at
a time and at most 10 s; an outdated one is dropped.

| `dj-mode` | Brings, to follow the song before | Asks | `guest` |
|---|---|---|---|
| `discover` (default) | never or not for 180 days heard, and proven (heart, 4 stars, 5 plays) songs in turns; none played today or yesterday | `getSimilarSongs2` (so a plugin such as Musikgraph answers); AudioMuse-AI if that holds nothing fit, at most 10 of its songs looked up | `never-heard`, `long-ago`, `loved`, `often` |
| `similar` | the nearest in sound, however often or lately heard | AudioMuse-AI | `similar` |
| `same-artist` | a song of the same artist (the only one that may stand beside its artist): told by the ids in `artists`, so "Air feat. Beck" counts; by the name shown only where a song has no ids | the albums of the artist's id (`getArtist`, up to 10 with `getAlbum`); `search3` by name where the song has no id or they give none | `same-artist` |
| `same-time` | alike and at most 3 years apart; a song without a year is none | AudioMuse-AI, up to 30 songs looked up; not asked where the song before has no year | `same-time` |
| `bridge` | the middle of the way to the song after | AudioMuse-AI's path (its requests within the 10 s together); else Navidrome `findSonicPath` (needs a plugin there) | `bridge` |
| `mood` | three songs that sound like it, no artist twice in a row; then the list goes on | AudioMuse-AI | `mood` |

Common to all modes: none between two songs that may follow each other on their album (by number
or the album's list; in doubt they do), inside the "Als Nächstes" block, after the last own
song, or with `repeat` on. A guest is not in the queue already, not played since klang started,
not rated one star, and (but for `same-artist`) not by the artist of the song before or after
it. Each entry of `queue` says why in `guest` (null: own song). A guest taken out does not come
into that list again. Repeat on, or no own song left after it, takes the guest to come out
(guests already played leave as repeat all starts over); off, or another mode, takes out the
guests to come, also of queues laid aside or loaded; shuffle takes them out and places new
ones. Without a fitting answer there is no guest and no message.
A mode is an entry in `core/dj/modes.rs` and a row in `dj.js`. The levels' tooltips say for
`mood` after how many own songs its three come. The names in the settings file
stay as they are; a `dj` or `dj-mode` this klang does not know reads as `off` or `discover`.
In the window (`DjSwitch.qml`, above the queue in `NowTab`, shown with the queue's header while
`status.guests` is true: not on a station, radio, mix or mode queue): the switch "DJ" (Off,
Rare, Sometimes, Often; while repeating its tooltips say no guests come), and while the DJ is on
a chip for each mode with a sentence on the chosen one. Without AudioMuse-AI "Ähnlich", "Gleiche
Zeit" and "Stimmung halten" are off and a line says why. "DJ: …" and "DJ-Modus: …" (only the
modes that work) in the palette. A guest's row has an accent "✦" before its title and says "from
the DJ, <why> · artist" (`dj.js`; only "from the DJ" for a reason the window does not know); it
is not shown or read as selected. Its "−" takes it out. Test: `tst_dj.qml`.

**Before the song** (`NowTab`). With entries in the queue before the one that plays or waits,
the heading of "what comes" is a switch, "Als Nächstes | Davor" ("Next | Earlier"). "Davor"
lists them newest first: also songs skipped over, or left of an album put on in its middle.
A tap is `jump`: from there on, so the song playing and the rest come again. The row's button is
`queueAdd(…, "next")`. No dragging or removing there, no save and clear. It opens on what comes,
and goes back to it with another list or when nothing is before the song (repeat all began
again). A new song adds a row on top; while the pointer is over the rows they wait for it to
leave. Only the queue: what another list replaced is under "Weiterhören". Tests: `tst_now_past.qml`.

The queue survives a restart (`queue.yaml` beside the listening log; not in the demo), and so do those in `begun` (`begun.yaml`). It comes back silent:
`status.song` is null, `waits` says at which second its song goes on, and `resume()` lets it.
`waits` stays until that song is there (it is named in `status.song`, at that second). `stop()`
and a scene whose parts sound make it wait the same
way, and `resume()` lets it go on once the scene is ended (`[]`); after a restart alike songs follow it, also when
it was to end in silence. If none of its songs had begun, `waits` is null and `resume()` starts the first.

**The queue on the server.** A kept queue is also saved on Navidrome (`savePlayQueue`), with its
song and second, as `klang (<machine>)`: on another song, a changed list, pause, stop, the end and
on closing (which waits 2 s at most), at most once in 10 s. A mode's scene is not saved, an empty
queue never. Each save first looks (`getPlayQueue`), as do opening the player and a window that
comes (at most once a minute). A queue another device saved after the own last save (before the
first one: whenever) goes to `begun` and is saved over only once it stands
there; the queue here stays. Not listed: an empty one, one with the same songs at the same song
within 5 s, and one already listed once (taken up or removed, also after a restart). What was
saved and seen is kept in `serverqueue.yaml` beside `queue.yaml`. A server that does not answer
or keeps no queues changes nothing but a line in the log; a save that failed is tried again
after 5 min, or with the next change. The server knows only the song's id, not its place: of a song
twice in the queue the first counts. Nor does it know an end: a queue played through on
another device is listed at its last song. The demo and `klang-cli` save none.
