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

## Play

| Call on `app` | What is heard |
|---|---|
| `radio(what, id)` | A radio that stays near an album (`what` `"album"`) or an artist (`"artist"`). Returns a load id (`loaded`, kind `radio`; `empty` and `failed` as for any load). The first song of the album (of the artist: of their first album) plays now, cut, and goes to `begun` like what the person puts on (kind `radio`). After it come songs near the seeds, one seed after the other: the album's songs, or one song of each album in turn, up to 24. Without AudioMuse-AI the songs after are random. A radio taken up again from `begun` goes on after its song as `play(id)` does (the seeds are not kept). |
| `loadStations()` | `stations`: the stations there are, `[{id, kind, songs?}]` in the dial's order (no names, QML gives them: `stations.js`). `id`: `mixed` (anything), `loved` (hearts, and songs with four or five stars on the best rated albums: the server has no list of rated songs), `fresh` (the 20 albums added last), `dusty` (songs played, last over 180 days ago, of the most played albums heard that long ago), `decade:1990` (by the song's year), `mood:calm`, `awake`, `dark`, `bright` (the lowest or highest 30 % of energy or valence, ranked among 200 random songs). `kind`: `mix`, `decade`, `mood`. A station with fewer than 15 songs is left out; moods need AudioMuse-AI and give no `songs` (a score is asked per song only when tuned). No genres, no internet radio (a later group). Kind `stations`, only the last one asked fills it. |
| `tune(id)` | The station plays without end: a song of it (not the one playing) is put on as by `radio` (it goes to `begun`, there as kind `radio`; taken up again, alike songs follow, not the station), then random songs of the station: none of the last half of the pool (at most 100), not the same artist twice in a row where another is there; a pool that is through is loaded anew. `status.station` names it until other music is chosen (`play`, `playList`, `playFrom`, `queueList`, `fadeTo`, `radio`, `takeUp`, `undo`; not by queue edits or `jump`); under a mode's scene it is null and comes back with the queue. It turns `repeat` off, as `radio` does. The station on already goes on with its song, also out of a pause. Not kept over a restart. Returns a load id (kind `tune`; `failed` for an unknown id, `empty` without songs; only the last choice plays: other music, a mode's scene or ambience, a radio or a stop asked for while it loads makes it `replaced`; the same holds for `radio`). |
| `loadRadios()` | `radios`: the internet radios the server keeps, `[{id, name, cover, homePage}]`, never their addresses. Returns a load id (kind `radios`). |
| `orderRadios(ids)`, `orderKept(ids)` | The person's own order (`ids` is JSON `[id]`) of the server's internet radios (then `loadRadios` brings them so) and of the stations kept, by their `kept` (`kept` follows). Kept here, in `radio-order.yaml` (`server`, `kept`) in klang's data folder, not on the server. A station it does not name (a new one) comes below. One it names that is not listed (gone, another server) is passed over and keeps its place beside its neighbour through a move (at most 500 ids a list). A file that cannot be read, or with something else where a list belongs, is set aside. Until the first move the kept ones are newest first. What cannot be written is said (`trouble`), and the list shows the old order again. |
| `tuneLive(id)` | Plays the internet radio (below, "Internet radio"); the service asks the server for the list and takes the one with `id`. Returns a load id (kind `tune`; `failed` for an unknown id or without a server; a wish that failed is forgotten, it never starts later). The one on already goes on, also out of a pause. Only the last choice plays, as for `tune`. The stations tab and the command palette offer it. |
| `loadPlaces()` | `places`: the places of the world's internet radios (below), `[{id, name, country, kind, lat, lon, stations}]`, the most stations first. `id` stays the same when the list is renewed; `name` is German for a German locale where the list knows it; `kind` `"town"` (a point: that town's) or `"area"` (only a country, state or region: `lat`, `lon` its middle); `stations` their number. Kind `places`, only the last one asked fills it. Without the setting `radio-browser` it is `failed` with `no-consent` (no `trouble`), and nothing goes out. |
| `loadKept()`, `keepStation(id)`, `dropStation(id)` | `kept`: the stations of the world's radios the person keeps, in the person's order (`orderKept`), else newest first, `[{id, kept, also?, ids, name, placeId, place, country, gone}]`, never an address. `also`: the other ids kept that are of this row; `orderKept` sends them behind `kept`, so they move with it. `ids`: the ids the list has the station under now (without a list, or `gone`: `kept`); one that plays is found by any of them. Two entries that are one station in the list are one row; dropping it drops those whose own id is of that station, and the one kept under the id asked. One that only another id leads there stays and then shows. The window knows the station on by `id`, `kept` or `ids`, and tunes a row by `kept`; so is the station left for the next `klangd`. `keepStation` takes a station of the list at hand by any of its ids (nothing without a list); `dropStation` takes `kept`, the id it is kept under, which after a renewal of the list may differ from `id`, the one it plays by now. `gone`: the list at hand has it no more. Without the setting `radio-browser` they are told as the file has them, none `gone`, and nothing goes out. `loadKept` reads the list on disk for them and asks nobody (without one, none is `gone`) and returns a load id (kind `kept`); the other two tell `kept` at once. What cannot be written does not change and is said (`trouble`). |
| `loadPlace(id)` | `place`: `{id, stations: [{id, name, tags, codec, bitrate, secure}]}`, never addresses; encrypted stations (`secure`) first, each half the busiest first. `failed` for an unknown id and as `loadPlaces` without consent. Kind `place`, only the last one asked fills it. |
| `findPlaces(text)` | `placeHits`: `{text, places: [id], stations: [{id, name, tags, codec, bitrate, secure, placeId}]}`, the places (by town or country) and stations (by name, genre, town or country) that hold every word of `text`, at most 50 of each, the busiest first; 100 characters of `text` are read. `empty` where nothing does; as `loadPlaces` without consent. Kind `findPlaces`, only the last one asked fills it. |
| `tuneStation(id)` | As `tuneLive`, for a station of `place`; `status.onAir` (and `airWaits`) then name it in `station` (its id) and its place in `placeId`, both null for a server's radio. Returns a load id (kind `tune`; `failed` for an unknown id, or `no-consent`). |
| `findHeadphones(text)` | `headphones`: `{text, hits: [{id, vendor, model, profiles: [{author, details, preamp, bands, cut, unknown}]}]}`, the headphones of OPRA (below, "Headphone profiles") whose name fits `text`, best first, at most 30; 100 characters of `text` are read. An empty `text` only loads the list (`empty`). `bands` as `dsp.eq.bands`; `cut`: bands beyond the 10 there is room for; `unknown`: kinds left out. Returns a load id (kind `findHeadphones`, only the last one asked fills it). Without the setting `opra` it is `failed` with `no-consent` (no `trouble`), and nothing goes out. Needs no Navidrome answer beyond the open player. |
| `leaveLive()` | Leaves the internet radio for the queue. Nothing without one, or under a mode's scene over it. |
| `play(id)` | That song now, cut. Then songs that sound alike. |
| `playList(idsJson, fade, after)` | The songs in order, the first faded in over `fade` s (0 cuts). `after` is `"next"` (then alike songs) or `"stop"` (the last song plays to its own end, no transition, then silence). `[]` stops. |
| `queueList(idsJson)` | What follows the song playing now; it plays on undisturbed. |
| `fadeTo(id, fade)` | One song faded in; what follows sounds like it. |
| `scene(json, fade)` | A mode's own scene: `[{id, gain, start, once, place: {x, y, z}, strip: {bass, mid, high, highpass, lowpass}}]`, all but `id` optional (a looping, flat voice at full level; pass `gain` explicitly); each song once (the first part counts). Levels glide over `fade` s; a song left out fades out. Call it as often as you like (Wetter: 4×/s); unchanged parts keep singing. Each part may play once (it leaves at its end), sound from a place around the listener (metres, +y ahead, +x right) and through its own strip (dB, Hz). Parts sounding keep playing and move. A part played once stays over while the mode keeps listing it; left out once and listed again, it plays anew. A scene replaces a song `play` or `fadeTo` started: it leaves, the parts begin as sources of their own (from their `start`); a part naming that song keeps it and plays on instead of restarting. |
| `toQueue(fade)` | Ends a mode's scene: over `fade` s its voices give way to the queue's song, from the second it waits at; a pause stays, and so does silence: a queue that did not play as the first mode opened does not start. Voices still loading never sing. A song asked for before the scene still comes (and ends a pause if it would have, unless paused again since), as does the one after a song that ended under it or just before, or that a skip went to. After a scene whose sounds all broke, the queue comes back as if they still sounded. Else, if no voice sounded yet, what plays goes on and silence stays; a queue played to its end does not begin again. Over an internet radio it comes back to that. Nothing without a scene: a station stays. `PlayerPage` calls it when it opens, the window as a `queue` mode does while music plays or waits under a mode. |
| `ambience(mode, fade)` | The mode's own sound (`klang_dsp::ambience`, a generated loop, rendered once into the cache folder `ambience-1/<mode>.wav`), faded in over `fade` seconds as a scene of one looping part; the window asks as it makes a mode's page (not for the player, not when the settings close) if the mode opens with it (below, "Opening a mode"), 1.5 s. It is no song: `status.song` is null, `status.ambience` names the mode; no history, no scrobble. Every other play command, a `scene` with parts and `toQueue` end it (an empty `scene` leaves it). The queue waits; `toQueue` brings it back as it was: playing, paused, or silent. A mode without a sound ends the scene before. A sound that will not play even when made anew, or cannot be made anew, is told as `Trouble`, not `Failed`, and the music comes back at once, as with `toQueue`. A first render that fails is only logged. `resume()` brings a waiting song back over 1.5 s. The files (about 3.6 MB each) do not count towards `audio_gb`. Setting `ambience` (default true; off: the call does nothing, and a sounding one ends). Asked before `ready`, it is dropped: for the mode a window opens in, it waits for the player and asks only while nothing plays, so the music goes on when the window comes back. |
| `playFrom(idsJson, at, after, guests)` | The songs are the queue, played from the one at index `at`, also out of a pause. `guests`: `"welcome"` lets the DJ (below, "The DJ") put songs between them; `"never"` for lists a mix or a mode chose (also with `after` `"stop"`). If that song cannot be found, nothing changes and `trouble` says why. Before `ready` it does nothing. For what the person puts on: left before its end, it goes to `begun`. A mode's own lists use `playList`. |
| Tapping a song | A tap on a song of an album, a playlist (its suggestions too), an artist's top songs, "Looking back" or "Listening history" is `playFrom` with the list from there; with the setting `tap-plays-one` (default false; settings, "Tapping a song") with that song alone (`songs.js`, `tap`). Either way `after` is `"next"`: alike songs follow. The buttons "Play", "Play all" still take the whole list; the search always plays one song; modes (Block, Satz …) keep their own way. |
| `undo()` | The queue the last `playFrom` (or radio, station) replaced plays again at its song and second, also out of a pause; the queue that replaced it is dropped, not laid aside, and the replaced one leaves `begun` if it was there. `repeat` stays off where a radio or station turned it off. Possible only while `status.undo` is not null: until the next `playFrom`, `takeUp`, `scene` or 30 s after the replace; nothing playing before means none. Also for a queue only looked into (heard under 30 s). `PlayerPage` shows the notice "Queue replaced" with the button "Undo" while it is. |
| `takeUp(id)`, `forget(id)` | A queue of `begun` plays on from its place, also out of a pause, and the one playing goes to `begun` in turn; or it is dropped. |
| `jump(key)`, `skip()`, `back()` | That entry of the queue, the next song (with smart mix from the next bar line, "Next on the beat" below), the one before (more than 3 s into a song, or with none before: its start). A new song also ends a pause; going to the start does not. |
| `queueAdd(idsJson, spot)`, `queueMove(key, before)`, `queueRemove(key)`, `queueClear()` | Change the queue while the song plays on. `spot`: `"next"` or `"end"`; `before`: the key it goes in front of, below 0 the end. The song playing cannot be removed; clearing takes out what is still to come. Songs added with `"next"` are marked: a new one goes after the block of marked songs still to come (the first run of them after the song playing), so several keep the order they came in. A mark goes when the song plays, when a move takes it out of the block (or splits the block), and with a new list; going back keeps it (songs heard before then come again ahead of the block, under no heading). Kept over a restart. |
| `reopenOutput()` | Opens the chosen output anew: after it was gone the music plays on the default one and does not go back by itself. The settings call it from "Back to <name>" and when the same device is chosen again. `status.output` is `{id, held: "asked" \| "fallback", sharing: "shared" \| "exclusive", rate, format: "f32" \| "i32" \| "i24" \| "i16"}` or null (no output open, or it was lost): the device played into, whether it stands in for the chosen one (`KLANG_DEVICE` counts as the choice), whether klang has it alone, its rate in Hz and the samples it takes. `status.notExclusive` is `"busy"` (another program plays on it), `"reserved"` (another keeps it), `"no-card"` (no card of its own), `"taken"` (another program asked for it and got it: klang plays on the default device and does not take it back by itself), `"failed"` or null: why the chosen device is not open alone though `output.sharing` asks for it. It stays until it is open alone, or another device, layout or sharing is chosen. |
| `pause()`, `resume()`, `stop()`, `seek(s)` | As named. `ModePage` already has pause/play and volume in its bar (`ModeBar`), `NowTab` the everyday controls, below them the volume (`VolumeRow`: mute, slider, wheel in steps of 5 %; only with a song) and the queue (under the headings "Up next" and "Later" while some songs are marked). `PlayerPage` has keys while it is on top: Space play/pause (not in a text field; on a focused control it presses that), Ctrl+Right/Left next/back, Ctrl+Up/Down volume by 5 %, Ctrl+1 to 5 the tabs (Now, Search, Albums, Stations, Modes; narrow, "Now playing" is "Now" where the five words do not fit), Ctrl+, the settings, Ctrl+Plus/Minus/0 the tempo (where it can be changed). The keyboard focus moves only off what another tab or a narrower window hides, never onto a control (the search field excepted): Space then pauses, Tab leads into the tab shown, and what was hidden has the focus back once seen, while it still exists (`bringKeys`). Ctrl+Q quits, on every page (`QuitKey.qml`, not only `PlayerPage`). Ctrl+K (or Ctrl+Shift+P) opens the command palette (`KanteCommandPalette` in `PlayerPage.qml`, commands and runner in `commands.js`; shortcuts shown in the UI language): type, every word must be in the German or English name; arrows move, Enter runs, Escape closes. It offers play/pause, next, back, volume, shuffle, repeat, the tempo (where it can be changed), the sleep timer, the tabs, "Looking back", the settings, every station ("Station: 90s", asked for when the palette first opens), every mode and "Quit", each through the call the button makes; with no match, one entry searches for the text. |
| `sleep(kind, minutes)` | The sleep timer. `kind`: `"off"`; `"after"` (`minutes` > 0): then the volume falls over 10 s and the music pauses; `"song"`: the song playing plays to its end and the music pauses there, no mix into the next one, which waits in the queue (`waits` is 0 there) and goes on with `resume()`. Once it has paused the music the timer is off; a new choice replaces it, a skip keeps it for the song then playing. At the song's end with nothing yet to follow (empty queue, or the chooser still asking), `resume()` plays the ended song again. `status.sleep` is `{kind: "off" \| "after" \| "song", left: seconds until the fade or null}`. `NowTab` has the menu (clock button) and shows what is left. |
| `shuffle()` | Puts the songs still to come in random order (Fisher–Yates, seeded from the clock). The song playing and the "Als Nächstes" block stay where they are; a next song already picked makes way for the new one. |
| `repeat(mode)` | `"off"`, `"one"` (the song is lined up behind itself like any next song (same transition); a skip still goes on to the next entry; the sleep timer's song end wins and pauses) or `"all"` (after the last entry the queue goes on at its first, not the chooser). If the song's copy cannot be fetched (with `"one"`, or `"all"` on a one-song queue), the repeat turns off and what follows comes; the failure is reported. Kept over a restart with the queue. `status.repeat` is the mode. `NowTab` has both buttons beside the playback controls (repeat goes off, all, one). |
| `setWindowActive(active)` | `Main.qml` tells whether the window is the active one (`onActiveChanged`). While it is not, a new song gives a desktop notification (see Notification below). Until told, the window counts as active. |
| `setWindowMini()` | `Windows.qml` tells that the miniplayer is the only window (beside the big one that one counts): no notice for a new song while it is open, none that klang plays on when it closes. |
| `setSetting(key, value)` | One setting (`output.volume`, `mix.mode`, …), saved and handed to the player, which applies at once what changed: output device, sharing and layout (the song plays on), volume, sound, loudness (the song plays on, its level glides there), mix, haptics prefs (servers and cache on the next start). Transfer: `transcode` is `{format: original|opus|mp3, kbps}` (default original; a missing key keeps it): the stream call then carries Subsonic `format` and `maxBitRate`, the original sends neither. It applies to songs fetched after the change; files kept stay. A transcode is cached under its own key (`<id>~opus128.opus`), so it is never taken for the original and back. `output.sharing` is `"shared"` (default; a missing key too) or `"exclusive"`: the chosen device is opened alone, as `reopenOutput` and the start do. The default device (`output.device` null) is always shared; the value is kept. `output.rates` is `"follow"` (default; a missing key too) or `"fixed"` and counts only for a card had alone: with `follow` it takes each song's rate between two songs, with `fixed` it keeps one and the others are converted. A change opens a card had alone anew (a short silence, also mid-song; to `follow` it keeps the rate it runs at until the next song); a card refused or given to another program is not asked for again. The settings page has the switch "Always convert" under "Exclusive", only while that is on (test `tst_exclusive.qml`). The settings page row "Transfer" offers Original, Opus 128, Opus 192, MP3 320 (`SettingsPage.qml`, test `tst_settings.qml`). The demo ignores it. `theme.*` is the window's look: its style and the colours of "Own" (below, "Look"); the player ignores it. `output.heard` follows by itself: the last volume above silence, what unmuting goes back to. `value` is JSON text: `JSON.stringify(0.8)`, `JSON.stringify("smart")`. |
| `setSound(device, changes)` | Changes to the equalizer or preamp of the output `device` (`""`: none): `changes` is JSON `{key: value}` of `dsp.eq.enabled`, `dsp.eq.bands`, `dsp.preamp-db`, `eq-profile`, taken whole, or not at all where another device is there (below, "Equalizer per output device"). |

An id the app has not seen yet is looked up in the library first (blocking). Ids the
library does not know are left out without a word: `play` and `playList` with none left stop the music, `fadeTo` does
nothing.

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

**What plays, told to the server.** Where Navidrome lists the OpenSubsonic extension
`playbackReport` (asked once, `getOpenSubsonicExtensions`), klang reports the queue's song
with `reportPlayback` as "klang (<machine>)": another song, pause, resume, stop (also for a
mode, a station, the queue's end after 5 s and on closing), another tempo, and a place more
than 3 s from what the server works out (a seek, a stall). No heartbeat. A thread of its own
sends; only the latest goes. A failure (also of the question for the extension) is one line
in the log; the report goes again every 30 s, the place worked out anew, 5 times at most. Always `ignoreScrobble`: plays
are counted by klang's scrobble alone. The "now playing" scrobble is then left out. Other
servers get that scrobble as before. Code: `player/src/runner/report.rs`. A play
whose scrobble fails because the server is away is not sent later (#365).

**Before the song** (`NowTab`). With entries in the queue before the one that plays or waits,
the heading of "what comes" is a switch, "Als Nächstes | Davor" ("Next | Earlier"). "Davor"
lists them newest first: also songs skipped over, or left of an album put on in its middle.
A tap is `jump`: from there on, so the song playing and the rest come again. The row's button is
`queueAdd(…, "next")`. No dragging or removing there, no save and clear. It opens on what comes,
and goes back to it with another list or when nothing is before the song (repeat all began
again). A new song adds a row on top; while the pointer is over the rows they wait for it to
leave. Only the queue: what another list replaced is under "Weiterhören". Tests: `tst_now_past.qml`.

**Tempo.** The songs play at 50 to 200 % in steps of 5, at the same pitch (Signalsmith
Stretch). Offered only with the setting `tempo-button` (default off; row "Change the tempo" in the settings);
switched off, the tempo is normal and stays so. It holds for the following songs until set
back and is normal again after a restart; under a mode and on an internet radio it is normal.
`status.tempo` is the percent where it can be changed, else null. `position`, `length`, seeks,
lyrics, scrobbles and the listening log count in the song's seconds; transitions, smart mixes
too, happen in them, so they are shorter at a faster tempo. At 100 % the sound is bit for bit
as without it. A change into or out of 100 % fades over 20 ms; after a start or a seek the
song is heard as soon as at 100 %. `Ended` and `Started` come when they are heard. Changed by
`setTempo(percent)` (the wire's `Tempo {percent}`) and MPRIS `Rate`.
Shown where `status.tempo` is not null: in `NowTab` a button beside the song's name
(`TempoButton`, as wide as its widest mark: a symbol at 100 %, else "110 %"; it opens − / +, 50, 75, 100, 125, 150, 200 and
"Normal"; it closes with its button), in the miniplayer only the mark at another tempo, at the end
of the row with "Open the window" (a tap resets). Without a song, keys and palette change nothing. Keys Ctrl+Plus,
Ctrl+Minus (5 % steps), Ctrl+0 (normal) and three palette entries. Clock times count it ("until
21:14" of the queue, Linie, Fahrzeit, Block; the Clock display runs with it); "1:42 / 3:51"
stays the song's. Fahrzeit fills the drive with more or fewer songs: the plan is fixed in song
seconds on setting off (minutes times tempo), and the drive ends when they are played, so a change
on the way moves the arrival (the rest at the present tempo plus the time gone by). Tests:
`tst_mode_fahrzeit.qml`, `tst_now.qml`, `tst_mini.qml`, `tst_player.qml`, `tst_palette.qml`,
`tst_settings.qml`, the modes' tests.

What a later klang may write into a choice and this one does not know never costs the file,
whatever its shape (a word, a number, a list, a map, a YAML tag): it reads as the default. So in
the queue (`guests`, `by`, `repeat`, a guest's reason, then shown as "from the DJ"; `begun.yaml`
too) and in every choice of `settings.yaml`. The log says that a value was left aside, not which
(`klang_dsp::known`; `theme` says nothing). Only the file is read so: `setSetting` with a value
klang does not know fails (`theme` takes it and shows the default). A value of the wrong kind
where a number or a text is meant still makes the file unreadable.

Saving `settings.yaml` keeps what klang does not know there (`settings/merge.rs`): names on any
level, and an unknown word of a choice until the person changes that very setting. Another shape
(a number, a list, a tag) is not kept. An unknown name in an equalizer band stays only while that
band is unchanged and no other is its equal. Nothing that may hold a password or token is kept;
neither are tags on names, names that are no text, or comments, nor what stands in one section
with them. An unknown number is written as YAML reads it (`1.10` becomes `1.1`); a number beyond 64 bits or a name
twice loses everything unknown. The queue's files keep nothing unknown.

The stations kept are in `stations.yaml` in klang's data folder (beside the listening log),
readable by the owner only: `version: 1` and `stations`, newest first, each `{id, other-ids,
name, place-id, place, place-german, country}`, no address. `id` is the entry of the list the
person kept and stays it; `other-ids` (left out when empty) are further ids seen for that
station, at most 16; one the list has at another station by now is taken out. An entry is the station of the list that has `id`; only
where none has, the first of `other-ids` that one has (`Directory::first_of`). A station is
kept where an entry is it by that rule, and the file never joins two entries. Each write brings
the entries whose `id` the list has up to it (names, `other-ids`); one whose `id` is missing is
not rewritten. A field changes only where the value klang reads does. The file is
read before every use, so a change from outside stays. What klang does not know there (any
`version`, fields, YAML tags, entries it cannot read) stays when it writes; comments are lost
and an unknown number is written as YAML reads it (`1.10` becomes `1.1`). A number beyond 64
bits or a name twice makes the file unreadable. A link stays a link, also to a file not there yet; one into
a folder that is not there is not replaced but the write fails (`later.yaml` and the queue's files too).

A file klang cannot read is set aside (`….yaml.unreadable`, a further one with its time in the
name), never over one set aside before.

Of the files klang writes only `stations.yaml` names its version; one without is of 0.1.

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

A song played now (`play`, `playFrom`, `jump`, `skip`, ...) begins while it is still downloading,
as soon as its first 256 KiB are there; it waits silently if playing catches up with the
download. Jumping inside it (`seek`, a resumed place) waits until the file is complete. What
follows is fetched whole first, so a smart mix may enter it anywhere.

Between songs the player mixes by itself: gapless, crossfade, or a beat-matched smart mix
(AudioMuse plan or one made here, `mix.mode`). Songs that follow each other on their album
(also over the end of a disc, or a gap in the track numbers where the library lists them one after the other) always join gapless, whatever `mix.mode` says. After a list come songs that sound alike
(radio with AudioMuse, shuffle without). The music ends (`status.song` empty) only when
the next song cannot be loaded or the radio has played all neighbours it knows.

**Next on the beat** (smart mix only; `player/src/core/beat.rs`, `smartmix/src/onbeat.rs`).
`skip()` out of a song of the queue lets it play to its next bar line, at least 0.5 s ahead
(so at most about a bar and a quarter more), where the next song enters on its first bar and
takes over in 2 bars. `status.skipWaits` is true until then; queue, `status.song`, history and
scrobble change when the next song begins, as at any transition, and `next.mix` shows it.
Needed: the bars of the whole song playing (the grid of `loadGrid`) and of the next one's
start, asked ahead, with tempos within the smart mix's limits. A skip never waits for an
analysis: without all that it cuts at once, as with other `mix.mode`s, out of a pause, under a
mode or station, with repeat one, the sleep timer's "end of song", while a mix runs, while the
next song is still being chosen, and near the end of a song. A second `skip()` while it waits
goes at once. A pause (the timer's too), a seek, going to the start, a jump or other music
call the mix off: the next song then comes as it would have. A queue edit that puts another
song next skips to that one at once.

The song playing keeps its tempo (ratio 1). The next one comes in at it, its bars on the
other's, and after the mix glides back to its own, at most 0.4 % per bar (6 % take 16 bars).
`mixing` ends with the mix. A second skip during the glide brings the song after in at the
tempo heard; a seek ends the glide. It cuts at once also where
the next song is too short (30 s must be left after the glide) and without an open output.
Smart mix off, stop and the sleep timer's "end of song" end the wait (the song then runs out);
the DJ off or of another mode takes a waiting guest out and skips to what comes instead.
A mix planned for the song's end (by klang or the server) that would begin before the glide is
over gives way to the plain crossfade. A mode that takes the song over lets it glide on.

## Know what plays

| Property | Content |
|---|---|
| `status` (JSON) | `{song, scene, ambience, rests, station, guests, next: {song, made, mix}, mixed, position, length, paused, sleep, tempo, repeat, undo, mixing, skipWaits, layout, binaural, voices: [{id, level, heard}], haptik, onAir, devices}`. `onAir` null, or the internet radio on: `{id, name, cover, homePage, state, title, song, why, station, placeId, held, behind, marks}` (below, "Internet radio"; `station` and `placeId` only for a station of the list, else null). `guests` true while the queue is one the DJ brings guests to; `song` null when idle; `scene` true while a mode's scene or ambience is on; `ambience` the mode whose ambience sounds, else null; `rests` true under a mode whose end brings no music back (the queue was paused or silent before it, or there is none); `station` the id of the station tuned to, else null; `next` null until the next song is chosen; `next.mix` (null until it waits in the engine) and `mixed` (how the song playing came in, if by a transition and not sought since; else null) are `{from: {id, title}, to: {id, title}, path: [[t, a, b]]}`: `t` seconds after the mix begins, `a` is the second of `from` and `b` of `to` that is heard; between points both run evenly, before the first and after the last at their own speed (1). After a skip on the beat the points go on after the mix while `to` glides back to its tempo, `a` standing still. `from` ends at the last `a`; `to` begins at the first `b`. In `mixed` they are where the mix really began: sought past its planned start, or with the next song chosen only after it, it begins where the song then is, and the path says so (cut where `from` runs out); `haptik` null without Intiface; `length` null when unknown; `binaural` false where the device cannot hear points binaurally (above 48 kHz; headphones are then heard as speakers); a voice's `level` is the gain it glides to, `heard` how loud it sounds now (after strip, curve and place fall-off; a peak, about 0.25 for a full-scale tone at level 1, released over ~0.3 s; 0 while it is silent); `mixing` 0..1 during a mix, else null. `undo` is `{kind, count, named}` (as an entry of `begun`) for what `undo()` would bring back, else null. `{}` until the player is open (`ready`). `made.by`: gapless, crossfade (`why`), server (`style`: AudioMuse-AI's `beat_mix`, `beat_rise`, `percussion_mix`, `eq_blend`, `filter_rise`, `vocal_handoff`, `crossfade`, or `other` for a name not known; `tempoFrom`, `tempoTo`: beats per minute it measured, each null if it sent none), here. |
| `queue` (JSON) | `{playing: key or null, waits: seconds or null, entries: [{key, broken, next, guest, song}]}` in playing order; `next` is the mark above, `guest` see "The DJ"; before `playing` what was played. An entry keeps its `key` while the queue lives (a song may stand twice). `playing` moves at once on a jump, `status.song` when the song is heard. |
| `level`, `low`, `mid`, `high` | Loudness 0..~1 as it reaches the ear (device latency compensated). |
| `beats` | +1 on every beat heard. |
| `spectrum` (JSON) | 32 values 0..1, 30 Hz–16 kHz, log-spaced; 0 is -70 dB or less, 1 full scale. |
| `samples` (JSON) | `{rate, samples: [l, r, …]}`: the last 2048 stereo frames of the mix, as measured for `level`: before EQ, width, limiter and volume, ±32767 full scale; empty unless a display called `watchSamples()` (each call needs its `unwatchSamples()`; the last one ends the sending). |
| `begun` (JSON) | Up to five queues put on with `playFrom` (or taken up) and left before their end for another queue, or whose rest a mode replaced (`queueList`), newest first: `[{id, kind, count, named, song, position}]`. `kind`: `album` (`named`: a song of it), `radio` (`named`: the song it began after), `songs` (`count`). `song` is the one it waits at, `position` its second. One more entry may be the queue another device saved on the server (see "The queue on the server"), with `from` (the device, or the program's name) and `changed` (Unix seconds it was saved). Not there: what the person left within 30 s of its first song, what was played to its end here, and an older place of the same songs. |
| `trouble` | Last problem in words for the person, also a Navidrome that does not answer or is not set up (every mode shows it). Cleared by `start()`, `reconnect()`, by a `setSetting` that worked and when the person closes the message, not when music plays again. |
| `ready`, `muse`, `connection` | Player open and Navidrome answered; AudioMuse there (only when `ready`); per-server state. |
| `presets` | Fetching the Milkdrop presets: `{state: loading\|done\|stopped\|failed, got, of, folder, why, run}`, `{}` before the first; `why`: unreachable, refused, full, archive, write, and with `done` "there" where nothing had to be loaded; `run` counts the fetches. |

## Hearts and stars

The server keeps them, for songs, albums and artists: `what` is `"song"`, `"album"` or `"artist"`.

| Call on `app` | Result |
|---|---|
| `star(what, id)`, `unstar(what, id)` | The heart (favourite), given or taken back. |
| `rate(what, id, stars)` | 1 to 5 stars; 0 takes them back. |

Songs, albums and artists carry `starred` and `rating` from when they were loaded. What changed since
lies over them in the property `marks` (JSON): `{id: {starred, rating}}`, where a missing
entry or field means "as the song says". A mark shows there at once and goes to the server in
the background, one after the other; if the server refuses, `trouble` says why and the last
word of the server comes back. The song the queue is at is asked anew once when it begins, so
marks made in another program show too. In QML `HeartButton` and `StarPicker` (`app`, `what`,
`item`) do all this; `marks.js` reads it.

## Covers

| Call on `app` | Result |
|---|---|
| `cover(id, size)` | The `file://` URL of the picture if it was loaded since klang opened, else `""` and a background load; a file kept from an earlier session also comes with `coverReady`, only soon. `id` is a song's or album's `cover` (JSON views: `cover`, the id or null; null means no picture). `size` is the width in pixels (the picture is square at most; ask the same sizes everywhere, each size is a file of its own); below 1, e.g. a width before the layout, nothing loads. |
| `coverReady(id, size, url)` | Fires once per load that `cover` started, after the picture is on disk; `url` is `""` when it failed. A failed cover is only logged, never `trouble`, and `cover` does not start it again (no loop) until the next `reconnect()` or window. Asked while its load runs, `cover` starts nothing; the one signal serves all askers: match `id` and `size`. |

A new connect asks the new server for what was still loading; the old one's answers are
dropped.

Asked before `ready`, a cover waits and loads once Navidrome answered; if none will (no
Navidrome, no player), it fails at once. Hundreds at once are fine: four loads run, the rest
queue, and the GUI never waits. Pictures are kept in the cache folder `covers` (200 MB, the
oldest go first). The demo draws abstract pictures from the album id (BMP), the same every
run, no two albums alike. In Rust: `Library::cover(id, size)` (blocking), `Library::cover_on_disk(id, size)` (the file if it is there, never loads). In QML `Cover.qml` (`app`, `art`, `pixels`) does the
asking and waiting. A loaded picture fades in (over the placeholder, or over the one before when `art` changes; `change: Cover.Change.AtOnce` drops that one at once, as album tiles do); from the memory cache or with reduced motion it is there at once. A held old picture leaves after 4 s if none comes (a cover that failed before is never reported again).

## Find songs

| Call | Result (property, then the report `loaded`) |
|---|---|
| `loadCatalog(n)` | `catalog`: songs with `energy`, `valence`, `bpm` (from AudioMuse scores). `energy` and `valence` are ranks (0 lowest, 1 highest) within what this load brought. |
| `loadCatalogWith(n, id)` | `catalog`: the same with the song `id` (one the app has seen) among them, ranked with them; left out if AudioMuse does not know it. |
| `loadSounds(idsJson)` | `catalog`: the same, for exactly the songs named (a JSON array of ids the app has seen, e.g. from `shelf`); their ranks are among these songs only, so compare songs within one load. |
| `loadShelf(order, n)` | `shelf`: albums with their songs, plays, last played, starred. |
| `loadAlbum(id)` | that album into `shelf`. An album, here and in every list, also carries what the server says about the release, a key only where it does: `version` (edition), `types` (e.g. `Album`, `EP`), `labels`, `originalYear`, `releaseYear`, `discs` (`[{disc, title}]`), `genres`, `moods` (names), `compilation` (true). OpenSubsonic; odd values are left out. `AlbumView` shows them as a line of facts and one of genres and moods, and heads a disc with its title. It links each album artist (the songs' `albumArtists` if several, else `artist`), heads the first song of each work with its name, and lists below the songs the credits of all songs: a row per contributor role, each person once, with instruments and, if not on every song, the track numbers (`2`, on several discs `2-5`; per instrument where they differ; a count, "1 of 3 songs", where a song has no number); four rows, then "more"; nothing if nobody is named. Test: `tst_album.qml`. |
| `loadAlbumNotes(id)` | `albumNotes`: `{id, notes}`, the server's notes on an album (`getAlbumInfo2`) as plain text, cleaned like an artist's `bio`; kind `albumNotes`, only the last one asked fills it. `empty` if there are none, also when the server fails: it is never `trouble`. Match `id`. `AlbumView` asks once the songs are in and shows four lines, with "more". |
| `find(text, n)` | `found`: `{songs, albums, artists}` for what was typed, up to `n` of each, best first; albums as in `albums`, an artist is `{id, name, count, cover, starred, rating}`. Ask at every letter: only the last one asked fills `found`. klang searches itself (below, "Its own search"), so typos and half words are found. |
| `loadGenres()` | `genres`: the library's genres, `[{name, albums}]` (`albums` their album count), to filter `loadAlbums` by with `genre:<name>` (no page asks it now: `AlbumsTab` reads the genres off the albums); kind `genres`, only the last one asked fills it, `empty` if there are none. The demo derives them from its albums. |
| `loadAlbums(order, n, offset)` | `albums`: one page of albums without their songs (`songs` is `[]`), in one request; `order` as in `loadShelf` (`newest`, `frequent`, `recent`, `name`, `starred`, `random`), `artist` (by artist name), `highest` (best rated first), `genre:<name>` (the albums of that genre, the server's `byGenre`; the name as `genres` gives it), or `years:1990:1999` for the albums of those years (both included, the server's `byYear`; `years:1999:1990`, the later year first, lists the newest first). The server sorts by one key (its `type`): there is no multi-level sort, and a genre or years order cannot be sorted further; `AlbumsTab` reads the whole library for that. The same strings work for `loadShelf`. For lists that grow: ask with the next `offset`; fewer than `n` is the end. |
| `AlbumsTab` (QML) | "Alben". Quick lists: a sort chooser (`order`: New, Often, Recent, Title A-Z, Artist A-Z, Rating, Random, Starred: `newest`, `frequent`, `recent`, `name`, `artist`, `highest`, `random`, `starred`), paged; only `frequent`, `recent` and `highest` are asked anew when the tab is shown again. "Filter +" (`AlbumFilterPopup`): decade (original year, else year), genre, mood, type, label, last heard (never, over 182 days, within 31), starred, at least n stars; several values of a kind are OR, kinds AND; each value with the number of albums it would leave, none shown that would leave none; a kind without data is not offered. With the popup open or a filter set the whole library is read once (`loadAlbums("name", 500, offset)`, `AlbumLibrary`), kept, asked anew when the tab is shown after 5 minutes or the server is checked again, and filtered and sorted in QML (`albumfilter.js`) by two keys (artist, year, title, plays, last heard, rating, each either way; unknown last). No sort by date added (albums carry none). Stars and hearts set since the read count only after the next one. "Keep" names filter and sort; up to 24, chips above (`KeptFilters`), kept by the window as `ui/albumFilters`. Test: `tst_albumfilter.qml`, `tst_albumstab.qml`, `tst_player.qml`. |
| (a song) | Every song in the views is `{id, title, artist, album, albumId, year, genre, genres, artists, albumArtists, contributors, duration, track, disc, bpm, plays, starred, rating, cover, file, loudness}`. `file` is `{format, bitrate, rate, depth, channels}` (suffix; kbit/s, Hz, bits; null where the server does not say, OpenSubsonic only), `loudness` `{trackGain, trackPeak, albumGain, albumPeak}` (dB; peaks linear; null without ReplayGain tags). `Booklet` shows them as the sound path: file and loudness for every song, plus, for the song playing, what klang does and the output (with `status.output`: shared or exclusive, the device's rate, and against the file's rate "converted from …" where they differ, "as the file" where a card had alone runs at it). The upmix is shown when the status `layout` is not stereo (the engine upmixes by the output layout, not by `dsp.upmix.layout`); the level is the ReplayGain value that applies (the other one if the chosen one is missing); the order is the chain's. Headphone hearing is not listed: it acts only on placed sources, and a song is flat. Volume and device are the settings and say so (a sleep fade or a not yet connected device may differ). The tempo and the device's real name are not reachable from QML, so they are not shown. `artists` and `albumArtists` are `[{id, name}]`, `contributors` `[{role, subRole, id, name}]` (`subRole` the instrument, or null), `genres` names; all empty from a server without OpenSubsonic. A person's `id` is the one for `loadArtist`. A classical song also has `works` (names) and `movements` (`[{name, number, count}]`, `number` and `count` null if not told); other songs have neither key. |
| `loadOutputs()` | `outputs`: this computer's sound cards, `[{id, name, isDefault, channels, exclusive}]` as the engine lists them (ids as `output.device` takes them; `exclusive`: the id names a card whose `front:` device is listed too, so it can be had alone — nothing is opened or reserved to tell); kind `outputs`, only the last one asked fills it. It needs no server and no player, so it also works when the chosen device does not open. Listing probes every card and can be slow; a card another program holds alone may be missing. |
| `eqCurve(eqJson, hzJson)` | Answers at once, in the window: the gain in dB of the EQ `eqJson` (as the setting `dsp.eq`) at each frequency of `hzJson`, from the filters' own coefficients at 48 kHz; `"[]"` if either is not that. |
| `loadArtist(id)` | `artist`: `{id, name, count, cover, starred, rating, albums, bio, similar, top}`; `id` is an album's `artistId` or an artist's `id`. `bio` is the biography as plain text (tags and the trailing Last.fm link removed; empty if the server has none), `similar` `[{id, name, cover}]`, `top` the artist's most heard songs, up to 10, as songs. Biography, similar artists and top songs are extras: if the server lacks them or fails, they stay empty; they are asked side by side after the artist, and the page waits for both (at most one call's time-out). The load is `empty` only when the page has nothing at all: no albums, songs, similar artists or biography. The picture is `cover`. `ArtistView` shows them, a tap on a top song plays the list from there, a similar artist opens its page. Roles (composer, …) are not shown. |
| `loadPlaylists()` | `playlists`: the server's playlists, smart ones too, `[{id, name, comment, owner, count, duration, cover, readonly}]` (`count` songs, `duration` seconds, `readonly` for a smart list or another person's). `empty` if there are none. |
| `loadPlaylist(id)` | `playlist`: one of them as above, plus `songs` (as in the catalog's songs) in the server's order. Only the last one asked fills it. In QML `PlaylistList` (a section of `StartView`, hidden while the server does not answer) lists them and offers "By rules …"; a tap opens `PlaylistView` in the tab's stack: name, comment, songs (a row plays the list from there with `playFrom`), "Play". Test: `tst_playlists.qml`. The demo world makes three of its own songs. |
| `renamePlaylist(id, name)`, `deletePlaylist(id)`, `removeFromPlaylist(id, index)`, `movePlaylistSong(id, from, to)` | Edit a playlist (Navidrome `updatePlaylist` with `name`, `deletePlaylist`, `updatePlaylist` with `songIndexToRemove`). A move reads the list and writes it whole with `createPlaylist` and the `playlistId` (Subsonic has no move); `from` and `to` are places from 0, `to` the place after the move; out of range it fails. All return a load id and end like `addToPlaylist` (`loaded`, kind `toPlaylist`, no player: `failed` at once). No property is set. In QML `PlaylistView`, for a playlist that is not `readonly`: "Rename" (`PlaylistNaming`, prefilled), "Delete" (a destructive `KanteDialog` asks first; `ok` goes back) and per song a "more" menu with "Move up", "Move down" (a step, no drag: a step needs no row that follows the hand) and "Remove from playlist"; the page loads the playlist again on `ok`, and `PlaylistList` loads the list again after any `toPlaylist` `ok`. Test: `tst_playlists.qml`. The demo keeps the edits in memory for the run; its smart list refuses them. |
| `loadRules(id)`, `saveRules(id, name, rulesJson)` | Smart playlists, which Navidrome fills itself. `loadRules` sets `rules`: `{id, name, editable, bpm, plain, rules}`; `id` "" asks for a playlist to be made (`rules` null). `rules`: `{match: "all"\|"any", conditions: [{field, op, value, to?}], sort, order: "asc"\|"desc", limit?}`. Fields and ops: `genre` is/isNot, `year` range/atLeast/atMost, `artist` and `album` contains/is, `title` contains, `loved` is (bool), `stars` atLeast, `lastPlayed` inTheLast/notInTheLast (days), `playCount` moreThan/lessThan, `added` inTheLast (days), `bpm` range/atLeast/atMost (offered if `bpm`: a sample of songs has a tempo). `sort`: title, artist, album, year, random, playCount, lastPlayed, added, stars, bpm. `editable` false: the server's rules say something else (nested, other fields, an `.nsp` file); klang never writes over them, renaming keeps them. `saveRules` changes `id`, or makes a private playlist for "", and reads it once so that it is filled; it ends as `addToPlaylist` does. Kind `rules`, only the last one asked fills it. There is no preview: Navidrome cannot evaluate rules without saving, so the count shows after saving. The first `loadRules` or `saveRules` signs in to Navidrome's own API (`/auth/login`, token in memory, renewed once on 401); nothing signs in at the start. This sign-in sends the password itself, not a checksum as Subsonic does: over https if the server offers it (an http address is first asked, without a secret, whether it leads there; led anywhere else it is not sent), else readable in the network, and only after a yes: until then `loadRules` ends `ok` with `plain`, the address of that server (else null), and signs in nowhere, and `saveRules` fails. The yes is the setting `navidrome.plain-login`, the address it counts for; the settings page shows it and takes it back. In QML `PlaylistRules` ("By rules …" in `PlaylistList`, "Rules" on an own smart playlist in `PlaylistView`, which can be renamed and deleted too) asks before changes not saved are left by "back" or `home()`. Test: `tst_rules.qml`, live: `tools/navidrome.sh test`. The demo works rules out on its songs; its own "Most played" has rules, but is not renamed or deleted. |
| `addToPlaylist(id, idsJson)`, `newPlaylist(name, idsJson)` | Append the songs to the playlist `id` (Navidrome `updatePlaylist`), or make a playlist `name` of them (`createPlaylist`). Both return a load id and end in `loaded` with kind `toPlaylist` (`ok` or `failed`; a failure is also `trouble`); several may be on their way. A write never waits for the player: before `ready` (or after a failed check) it ends `failed` at once, with `trouble`, and is not kept. No property is set: ask `loadPlaylists` / `loadPlaylist` again. In QML `PlaylistButton` (beside every `AddButton`: album header, playlist header, song rows of album, playlist, artist and search): a menu of the playlists that are not `readonly` and, if the settings name a user, are that user's, plus "New playlist…", which asks a name in a dialog; a tick shows when it went through. Test: `tst_toplaylist.qml`. `NowTab`'s queue header has "Save as playlist" (`saveQueue`, beside "clear"): it asks a name (prefilled "Queue <date>", selected; the dialog is `PlaylistNaming`, shared with `PlaylistButton`) and calls `newPlaylist` with the ids of the whole queue (played, playing, to come) in order, broken entries and the DJ's guests left out (the tooltip says so while there are some); off for an empty queue or one of guests only (the tooltip says why), a tick on `ok`; it sits in the queue's header like `clear`, so it shows only while something is still to come (with the last song playing it is hidden, even if songs have played). Test: `tst_now.qml`. The demo keeps the additions in memory for the run; its smart list refuses them. |
| `smoothPlaylist(id)` | Plays the playlist's songs so that each leads well into the next (sound, tempo, key); the playlist stays as it is. The first song stays first (the first AudioMuse-AI knows), songs it does not know keep their order at the end, a song twice stays twice, not right behind itself where another fits between. At most the first 2000 songs are asked about and ordered, the rest follow as they were. A song whose score fails (status 500, timeout, answer not readable) counts as unknown; three failures in a row (server gone, AudioMuse-AI not set up), or no score at all besides failures, end `failed` with the reason; a list AudioMuse-AI knows none of ends `failed` too. A pause asked while it loads holds it, as for a station; other music stops its asking. Put on like `playFrom` (goes to `begun`, `next` after it, no DJ guests). One score is asked per song, so a long list takes a while; only the last choice plays, as for `tune`. Kind `smooth`, `empty` for an empty list. In `PlaylistView` "Smooth order", for every playlist; off without AudioMuse-AI, with the reason under it. |
| `loadSuggestions(id)` | `suggestions`: `{id, songs}`, up to 24 songs that sound like the five added to the playlist last, none it has. Kind `suggestions`, only the last one asked fills it; `empty` without AudioMuse-AI (no `trouble`). `PlaylistView` shows six under a playlist that takes songs (`PlaylistSuggestions.qml`): "+" adds one and the next moves up; new ones are asked for only when all are used, or, after a failure or an answer without AudioMuse-AI, when the page is shown again, reloads, or AudioMuse-AI or the connection come. Tests: `tst_suggestions.qml`. |
| `loadPicks()` | `picks`: up to three albums to put on today, as in `albums`, each with a `reason`: `often` (played), `longAgo` (often once, not for 90 days), `barely` (hardly played, from a random sample). The first two stay for the day while nothing else is played. |
| `loadLater()` | `later`: the albums put aside to hear later, newest first, as in `albums`; one the server no longer has is left out. Also sets `laterIds`. |
| `noteLater(id)`, `unnoteLater(id)` | Put an album aside or take it off; `laterIds` (`[id]`, newest first, all noted albums) follows at once; what cannot be written does not change and is said (`trouble`). Kept over a restart in `later.yaml` beside the listening log (in the demo: in its cache folder). An album also leaves when a song of it was played to 30 s or further (the furthest point reached: a seek past counts). `laterIds` is not pushed then: it is read anew by `loadLater` and when the player opens. `AlbumView` has the toggle `LaterButton`; the start has the strip "Später hören" above "Zuletzt gehört". |
| `loadLately(n)` | `lately`: `{heard, added}`, up to `n` albums each, heard last and added last, as in `albums`. |
| `loadUnheard(n)` | `unheard`: up to `n` albums as in `albums`, taken from the 200 most played, last played 180 days ago or more (no last play: left out), most played first. The start shows them as "Lange nicht gehört", each with how long ago it was heard (`lastDays`). |
| `loadLyrics(id)` | `lyrics`: the words of a song, `{id, lines: [{at, text, words, also}]}`. `at` is the second a line is sung at, null in all lines of a text without times; an empty `text` is a gap between verses, or nobody singing. `words` `[{text, at, end}]` are the line's words or syllables, joined they are `text` (untimed text goes with the word before), `end` may be null; empty where the server times only lines (no OpenSubsonic songLyrics version 2, or its offsets are broken). `also` is `{translations: [{lang, text}], pronunciation}` (ISO 639 `lang`, `und`/`xxx` not known; transcription or null). Of several voices only the main one is there. Of several texts the first timed one; `empty` if the server has none. Match `id`: the song may have changed. In QML `LyricsView` (`app`, `songId`, `position`, `playable`) does all this: the words of the line sung light up as they are sung, transcription and translation (the system language's first) stand under their line, each switched off by its chip (kept as `uiPronunciation`, `uiTranslation` by the window). |
| `loadWave(id)` | `wave`: the loudness of a song over its length, `{id, points: [0..1]}`, 300 RMS values scaled so the loudest is 1. Needs the whole file: it joins a download that runs (never a second one) and then decodes it, so it can take as long as the download; kept in the cache folder `waves-1/` (YAML, two digits; the number is the analysis' version; folders of earlier ones are removed, a higher one stays) and answered from there next time. `failed` if the file does not decode. Match `id`. In QML `Waveform` (`app`, `songId`, `position`, `length`, `playable`) draws it over the seek slider of `NowTab`, not asking again for a song whose wave is there; a click or drag goes there. Its room is always there: without data a flat line stands in it (Accessible says it loads or there is none), the bars grow out of it, and on a new song the old ones sink first. |
| `loadWaveFine(id)` | `waveFine`: `{id, rate, low, mid, high}`, the loudness of a song in three bands (below 200 Hz, 200 to 2500 Hz, above), `rate` (50) values a second; each band a string, one character a value: its place in the base64 alphabet, 0 to 63, is the square root of the loudness, the loudest of all three bands 1. Needs the whole file, as `loadWave` does, and is made from the same decoding. Kept in the cache folder `bands-1/` (YAML; strings, not lists, to stay under 200 KB for the longest file), only once this was asked for; over 100 MB the oldest go. `loadWave` alone keeps nothing there, its bands stay in memory for the last few songs. `empty` with empty strings for a file over 20 minutes; `failed` if it does not decode. Unlike `loadWave` several may be on their way (`replaced` only while waiting for the player). Match `id`. |
| `loadGrid(id)` | `grid`: the bars of a song, `{id, bpm, bars: [seconds], loudness: [0..1]}`: where each bar begins and how loud it is, the loudest 1. klang computes it over the whole song with the analysis of the transitions (4/4 only; a song below about 70 BPM counts double, a beat it loses shifts every bar after it). Needs the whole file, as `loadWave` does; grid or verdict are kept in the cache folder `grids-1/` (YAML; the number as for `waves-1/`, and `beats-1/` for the ends the transitions are planned from). `empty` with no bars when there is none worth trusting (no beat, unsure, free tempo, a file over 20 minutes); `failed` if the file does not decode. Match `id`. |
| (displays in `NowTab`, called "Visualizer" in the GUI) | In the waveform's place the person may choose Spectrum (32 bars, falling peaks), Spectrogram (time to the left, frequency up, denser is stronger), Loudness (`level` of the last 20 s, dB), VU (300 ms needle, 0 VU = -14 dB of `level`) or Oscilloscope (mean of left and right over 384 frames, 8 ms at 48 kHz, from the rising zero crossing most like the picture before, so that also a bass stands still, up to 96 kHz; `ScopeDisplay.qml`, from `samples`), all of the mix before EQ, width, limiter and volume. The name under the display opens all of them as still pictures, the one pointed at or with the focus running (`Displays.qml`, popup by mouse or keys); the window keeps the choice (`ui/display`). All step once per frame of the screen, on springs (`LiveDisplay.qml`); only what is seen is computed (not scrolled away or minimised), and only while a song runs; at pause they come to rest in under a second. `samples` are asked for only while such a display draws. The stereo field is in the cover only. Not in the miniplayer. Tests: `tst_displays.qml`, `tst_displaymaths.qml`, `tst_scope.qml`. |
| (the running waveform, `RunningDisplay.qml`) | The display "Running waveform" (`running`): the head stands at a third, the song runs under it, 12 s across (wheel or `+`/`-`: 4 to 30 s), with its bar lines from `loadGrid` over the whole height (none where there is no grid worth trusting). One song has the whole height. Bands stacked from the middle: low, mid, high (legend below; the pointer says song, time and bar). `status.next.mix` puts the next song on a second lane once the mix is in the span (the first glides into the upper half, and back; at once without motion), warped so that what is heard together stands one under the other; `status.mixed` keeps both in place after the change of songs, until the song before has left; the lane then moves up. Dragging moves the song and seeks on release (a tap does nothing); Left and Right seek a bar back or on (5 s without bars). After a jump the reports of the 300 ms before are not followed. The wheel counts whole notches, sideways rolling does nothing, and while the list rolls it under the pointer the wheel stays the list's (`NotchWheel.qml`, as the volume). Unseen it asks for nothing. The position glides between the reports at `status.tempo`, stands at pause; with reduced motion it steps with the reports. Its pieces of 4 s are built once and only moved. On a station only the flat line is left, as with the waveform; a still picture in the chooser. Data: `RunningData.qml`, maths: `running.js`. Tests: `tst_runningwave.qml`, `tst_runningmaths.qml`. |
| (the cover in `NowTab`) | The square turns: cover, lyrics, display (`face`; on an internet radio cover and display only, without waveform and bar clock, which need a song: chosen, they show Night city there), only by the button under it (`read`); a tap on the square turns nothing, one on a timed line seeks. The display face (`CoverDisplay.qml`) holds one of the displays above, the Stereo field (`StereoDisplay.qml`: left against right turned by 45°, so mono stands upright, L, R, M, S marked, an afterglow; below, the correlation from -1 to +1) or a visualizer: Milkdrop (below) or one of klang's own, Night city (a house per spectrum band, windows lit by `level`, a tram at an even speed that follows the beat, a sixteenth of its way per beat of `beats`), Mountains (the spectra of the last seconds as ridges, hidden lines, the beat's ridge stronger), Prism (cut-corner frames that turn a step per beat and breathe with `low`) or Bar clock (`ClockDisplay.qml`: a tick per bar of `loadGrid` clockwise from 12, as long as the bar is loud, in groups of 4 and 16, the played ones in the cover's colour; the bar now a wedge that fills with its four beats; the bar number in the middle; a hand once round a minute; `low` swells the middle. Without a grid 60 marks count the seconds and the middle tells the time. The grid is asked for only while the clock is shown, not by its preview). Without beats for 2 s tram and prism follow `level`. The bar clock counts by the song's position, not by `beats`. The name in the corner opens all of them, still but the pointed or focused one; the window keeps the choice (`ui/visual`, first: Night city). klang's own take the cover's colour, use Kante's dark colours in every theme, are drawn by shaders and items (no `Canvas`), come to rest at pause and with reduced motion do not turn, glide or show the tram. Of them only Milkdrop is in the miniplayer. Tests: `tst_visuals.qml`, `tst_clock.qml`, `tst_motion.qml`. |
| (Milkdrop, `MilkdropDisplay.qml`) | The `.milk` presets of one folder (default `/usr/share/projectM/presets`; klang ships none), drawn on Vulkan by lactea, in the cover's square and, while it is the chosen visualizer, in the miniplayer's cover place: both show one preset. A preset changes by itself (about every half minute, on a bar where `loadGrid` knows it; on an internet radio also with a new title, unless the preset changed within the last 10 s) unless held. One that stays black for 3 s of audible music (nothing to make out but a few dots) is dropped like a broken one, unless held or chosen by hand (about 3 % of projectM's large collection are). Under the pointer or with the focus a bar: previous, next, hold, favourite, the preset's name; in the miniplayer only next and hold (`MilkdropBar.qml`). The first time, before anything is drawn, a card warns of flashing and offers to soften it. Paused, or on a station that is not heard, the picture comes to rest within a second (black: the song's or station's picture); opened paused it shows one still preset, or the song's cover where that one is black. A blend under way finishes first. Without presets, while loading, where none loads and without Vulkan one sentence says so. Full screen (#186): a button in the big window's bar or a double click on its picture opens a window of its own on that window's screen (`MilkdropWindow.qml`, `MilkdropFull.qml`): the picture alone, which chooses while it is seen, the others show its preset. A mouse move or a key shows title, transport and the preset bar for 3 s and the pointer with them; a new song or station title shows the title for 6 s. Esc, F11 or a double click leave it; closing the big window closes it. klang keeps no screen saver or screen lock away. Settings card "Milkdrop" (`MilkdropSettings.qml`): folder and how many presets it holds, "Download presets", only favourites, soften flashes (off). The download (`fetchPresets`, `stopPresets`, state in `presets`) first says source, size and that the licence is unclear, and sends nothing before a yes; klangd then fetches "Cream of the Crop" and the texture pack from GitHub at fixed commits (about 36 MB, 180 MB on disk) into a folder of their own, named after both commits (`$XDG_DATA_HOME/klang/milkdrop/cream-of-the-crop-0180df2-6368812`, or with `-2`, `-3` where something else has the name), with progress and Cancel. The folder appears only once it is whole and its content has the pinned sum, and is then chosen; one that is there already is chosen without loading. A download never replaces or removes anything but its own temporary folder (`.download-*` beside it, left behind if klangd ends meanwhile). Redirects are followed only to https. It ends with klangd: closing the window while nothing plays loses it. Kept by the window (`ui/milk…`). A favourite is the preset's content, not its path (`milkFavorites`: fingerprints, FNV-1a 64 of the text with CRLF as LF, 16 hex digits): it stays one in another folder or a newer collection, and a changed preset is none. "Only favourites" with none in the folder plays all of them and says so on the picture above the bar (not in the miniplayer; the settings card states the rule). The star cannot be pressed while the preset shown has no fingerprint; with a list it cannot read, its tooltip and the settings card say that the list stays in `window.conf` as it is. The card counts fingerprints only. The demo downloads into its own cache folder. Tests: `tst_milkdrop.qml`, `stage/dance/tests.rs`, `milk_test.rs`. |
| `loadHistory()` | `history`: one row per year and album from klang's own listening log: `{year, albumId, hours, album, artist, state, reason, songs, trackIds}`. The albums come along (one request per album, not per row): `songs` best first (played ones by plays, then the tracks from the second on), `trackIds` in album order. `state` is `ok`, `gone` (the server no longer has the album) or `failed` (`reason` says why); both come with no name and no songs. |
| `loadHeard(from, to, named)` | What was heard from `from` up to `to` (Unix seconds), into `heard`: `{from, to, first, before, songCount, songs, artists, albums, hours}`. `songs` `[{id, title, artist, albumId, album, cover, duration, plays, seconds}]`, most played first; `artists` `[{id, name, plays, seconds}]` (`id` "" if their songs are gone) and `albums` `[{id, name, artist, cover, plays, seconds}]`, longest first: of each the `named` best, at most 100 (one request per album; one the server no longer has is left out, and only three are tried for each one named; with 0 the server is asked nothing and only the first artist comes, without `id`, as the start page's sentence does it); `hours` `[{at, seconds}]`, one per hour that had music (`at` its begin; days and hours of day are the window's to work out, in its zone); `songCount` all different songs; `first` the oldest time in the log; `before` the seconds of the span as long just before, null unless the log reaches back that far. `empty` without an hour in the span (the property is still set); kind `heard`, only the last one asked fills it. Only entries of the log with a time count (`history.yaml`: `{year, album-id, seconds, song-id, artist, at, radio}`; `song-id`, `artist` and `at` since this page, older entries count for `loadHistory` alone; `radio: true` only where a radio or station chose the song). `at` is when the song began, taken as the time of the report minus the seconds heard. The demo lays its world's hours of this year and the last over their days, up to the clock's day (not `DEMO_TODAY`), and leaves its own log out. |
| `loadOnDay(spans, named)` | "On this day": `spans` is JSON `[[from, to]]`; `onDay` holds an entry shaped as `heard` for each span with an album to name, the others left out (`empty` with none): its `named` longest heard albums only, no songs, artists or hours. An album that cannot be had is passed over; `failed` only where one failed and none came, or three failed in a row (no more are asked then). The window sends the calendar day of `now` in each of the 20 years before, in its own time zone (`lookback.js`, `sameDay`): a year without 29 February has none on that day, and on 28 February of a common year the leap days of earlier years count too. The start page asks once a calendar day and connection, one that begins with `checking` (again after a failure, at once if the connection changed meanwhile), and shows a row of albums per year ("On this day 2025"), nothing without. Kind `onDay`, only the last one asked fills it. Test: `tst_onday.qml`. |
| `loadDiary(spans)` | "Listening history": `spans` is JSON `[[from, to]]`, the days newest first, in Unix seconds (`diary.js`: the last 90 local days). `diary` holds `{days: [{from, runs: [{kind, songs}]}], missing, unread, gone}`: days and runs newest first, a day without a play left out; `songs` as in `catalog`, each with `at`, in the order heard. The plays are Navidrome's, every one of them and no other (`GET /api/scrobble`, from 0.64, its own sign-in as for rules); one whose song the server does not give (gone, or in a library not shared with the person) is left out and counted (`gone`, distinct songs); songs that could not be fetched are counted too (`unread`, also logged). The page says both above the list, with "Try again" for `unread`. `at` is the server's time: what the app that played the song said (often its start), else when it told (klang: its end). `kind`: `album` (three or more songs of one album in a row), `radio` (songs a `radio` or a station of klang's chose), else `song` (one). `radio` is a label from klang's log and changes nothing else: an entry there with `radio`, of the same song, ending at most 120 s from the server's time. `missing` is null, or why the server cannot tell: `{why: "tooOld"}` (the sign-in worked, `/api/scrobble` is not there and `ping` names a version before 0.64), `{why: "plain", detail: address}` (http without the yes of `navidrome.plain-login`); both come with `empty`. A server that does not answer fails the load, as do a sign-in that answers 404 and a newer server without `/api/scrobble` or `/api/song` (a proxy that closes `/api`). The page loads anew when it is shown again, keeping the first row in sight where it stands (at the top it stays at the top); if that fails, the list stays and the reason is above it. So it does after the server is checked anew (`connection`). A server with scrobble history switched off cannot be told apart from one with nothing to tell. Songs come from the list of names where it has them, the rest 100 in one request (`GET /api/song?id=…`), 8 requests at a time; a request that fails leaves out only its songs, the load fails only if there is no song at all, and after three failures in a row nothing more is asked. A diary asked anew, or a window gone, ends the asking for the one before. `empty` without a day (the property is still set); kind `diary`, only the last one asked fills it. The page: `Diary.qml`, from "Looking back"; albums and radio open and close, a tap on a song plays its day from there (only that song with `tap-plays-one`), the button of an album or radio always does. The demo makes up 90 days up to the clock's now (`demo/diary.yaml`). Tests: `tst_diary.qml`, `diary/tests.rs`, `library/stream_tests/diary.rs`. |
| (`LookBack.qml`) | "Rückblick": the way in is the row under the start's lists (one sentence on the last 30 days; hidden without listening in them; read when the start is shown, not after each song) or "Rückblick" in the palette; Escape and back lead out. Chips: 30 days, this year, last year, all. Numbers (time heard against the span before, songs, days with music), a calendar (`KanteCalendarHeatmap`, in rows as wide as the page), a ring of the hours of day (`ClockRing.qml`; arrows pick an hour), the 10 most played songs (a tap plays them from there with `playFrom`, a button all), 5 artists and 5 albums. Maths in `lookback.js`. Test: `tst_lookback.qml`. |
| `describe(text, n)` | `described`: songs matching a sentence (AudioMuse CLAP). |
| `loadWay(fromWhat, from, toWhat, to, count)` | `way`: `{songs, same}`, up to `count` songs from one end to the other, both among them. An end is `"song"`, `"album"` or `"artist"` and its id; an album or artist stands there with its most played song (of an artist: of the 24 most played albums). The way is AudioMuse-AI's `find_path` (an instance without it gets klang's own greedy walk) and may be shorter than `count`; the first and last song are the ends asked for, also where AudioMuse-AI keeps their copies under one id, and no title of an artist comes twice in a row between them. `songs` empty: there is no way (AudioMuse does not know a song), or, with `same`, both ends are one song (also two copies of one recording). Kind `way`, only the last one asked fills it. |
| (`MixPage.qml`) | "Mischung": the way in is the first row of the start under "Suchen" or "Mischung" in the palette, both only with AudioMuse (`muse`). "Von" and "Nach" (`MixEnd.qml`: a field that finds artists, albums and songs; Enter takes the first hit, arrows walk them), length 10, 20 or 40, "Weg suchen". The way is listed before it plays: songs can be taken out; "Abspielen" is `playFrom` (so undoable, and `mix.mode` transitions as for any list; it plays on after it), "Als Playlist sichern", "Ändern". Escape and back lead out. Test: `tst_mix.qml`. |
| `nearest(valence, energy, skipJson)` | id of the catalog song nearest a mood point. |
| `nearestMany(valence, energy, bpm, count, skipJson)` | JSON array of `{id, dist}` for the `count` nearest songs, nearest first. `bpm` 0 judges by mood and energy only; above 0 tempo counts too: a song's gap is the octaves it lies from `bpm` (half and double time match, 0 to 0.5), joined to the mood distance like a third axis of weight 1 (`catalog::Tempo`). A song with unknown tempo has no gap. |
| `byTempo(bpm, skipJson)` | id nearest in tempo (half/double time count). |
| `bridgePath(from, to, steps)` | ids of stepping stones between two songs by sound. |
| `fillPlan(seconds, arcJson)` | JSON `[{id, at, len, cut}]`: catalog songs whose lengths add up to `seconds`, laid along an energy arc (`arcJson`: wanted energies 0..1, evenly spaced over the span, interpolated). Each song once, nearest the arc first (mood near the middle breaks ties); a song that fits the time left wins, only if none does the last is `cut` to the time. Songs under 60 s or of unknown length are no candidates; under 45 s left, the plan ends. Fewer songs than time: it ends early. Plays nothing: hand the ids to `playList(ids, fade, "stop")`, and call `stop()` at `seconds` when the last is `cut`. Needs a loaded catalog. |

Every `load…` call, `find` and `describe` return an integer id. When that load ends, the signal
`loaded(id, kind, outcome, reason)` fires once, after the property is set. `kind` is a name in
the table of `crates/wire/src/word.rs`. `outcome` is `ok`, `empty` (ok, nothing came),
`failed` (`reason` is the error text) or `replaced` (a newer load of the same kind took its
place while it still waited for the player; for a kind marked `Last` there also while it
ran). `outputs` never waits. Every other load asked for before `ready` waits for the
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

## In Rust (`klang-player`)

`Player::start(song, chooser, Start::Cut|Fade(s))`,
`play_list(songs, at, then, how, Pause::Keep|End)`, `put_on(songs, at, then)`, `take_up(id, then)`, `forget(id)`, `follow(songs, then)`, `choose(chooser)`,
`edit(Edit)`, `jump(key)`, `keep_queue(file)` (the app's: brings back and keeps the queue and those laid aside), `scene(Vec<Part>, fade)`, `to_queue(fade)`, `skip`, `back`, `pause`, `resume`, `seek`, `stop`, `set(settings)`;
`SettingsCell` (the one settings value: the app creates it and hands it to
`Player::open(cell, Muse::Ask|Skip)`/`with_library`/`demo`; `get`, `set` (only while no
player is open), `Player::set` writes the same cell and applies it, so the settings page works
with or without a player; `Muse::Skip` leaves AudioMuse-AI out; servers that are not set up or
not valid give a library whose every ask fails with that reason, the player still opens);
`events()` (`Playing`, `Next`, `Mixing`, `Failed`, `Idle`, `Trouble`, `Title`), `levels()`,
`status()`, `library()`, `devices()`, `connect_haptik(url)`, `haptics(Follow or Rest)` (at rest no device moves, whatever plays).

A **chooser** decides what follows the queue (`Chooser::next(&Context) -> Option<Song>`):
`Radio` (AudioMuse neighbours), `Seeded` (neighbours of a set of seed songs in turn: radio from an album or artist), `Tuned` (a station: `Library::stations`, `station_pool`; `Player::tune(station, pool)` puts it on), `Path` (towards a goal), `Shuffle`, `Silence` (nothing).
A new one goes in `crates/player/src/chooser.rs`.

The **library** (`Player::library()`): `song`, `search` ("Its own search" above), `random`, `albums`, `album`, `artist`, `picks`,
`shelf`, `mark`, `similar`, `describe`, `path`, `scores`, `catalog`, `history`, `look_back`, `fetch`, `cover`, `cover_on_disk`,
`internet_radios` (the stations the server keeps, see below). A station's address can carry a password: it
stays in the player, never in a log, the status or on the socket.

**Internet radios of the world** (`Library::radio_directory(&settings, age)`, `loadPlaces`,
`loadPlace`, `tuneStation`, #217; the mode "Globe" shows them). Answers only with `radio-browser: true` in the settings (off; else
`RadioNotAllowed`): then the whole list of [Radio Browser](https://www.radio-browser.info) is
asked for, at most once a week, and kept as `radios-1.yaml` in the cache; an old one stands when
asking fails or brings less than half as many, and asking waits a day then. Nothing is told back (no clicks, no votes), the User-Agent is `klang/<version>`.
- `places`: `{kind, name, german, country, lat, lon, stations}`, the most stations first. `kind`:
  `Town` (name and coordinates are the town's; up to 15 km size and nearness count
  together, so a much larger town wins over a nearer small one; farther from every town, up to 150 km, a station counts for the nearest. The town
  is one of the station's country); `Country`, `State`
  (a state of the USA) and `Region` (a German Land, a Spanish community …): no more is known,
  "somewhere in …".
- `stations`: `{id, name, url, wire, codec, bitrate, tags, country, popularity, place}`; a place
  lists its busiest first. One station in several formats is one entry (`also`: the ids of the
  others, `first_of(ids)` gives the station of the first id the list has, playing that entry);
  entries are one only with the same name (in
  doubt it is listed twice). It plays the address best to play among the most played entry,
  its address over https (only without a port or on 443), those with half its plays, and those
  with at least a tenth of them and 100 of their own; where none was played, the best of all. A kept station plays the
  entry it is kept under while the list has that one. `wire` `Plain`: http, readable on the way. HLS and video are left out (klang plays
  neither), and so are addresses into one's own network; `klang_live::tune` with `Reach::Outside` asks
  that again of every address on the way (list entry, redirect, what DNS says; also a
  public IPv6 address of the same home) and goes past a proxy, which would resolve names itself. Names are plain text.
- `search(words, most)`: places by town, region or country (both names; accents ignored,
  `koeln` finds Köln, `usa` the USA), stations by name, genre, town or country; every word
  must fit.
- Most stations say no coordinates. Then, in this order: a town their name says (one town of
  their country, a whole word, from 50 000 people); a large town their state field says (from
  500 000); the region it says; else somewhere in their country. A rule that could mean
  something else says nothing: where name and state field say places over 50 km apart, neither
  names a town.
- `id` (a place): kind, country and name, a town's also with its coordinates
  (`town/DE/Siegen@50.88,8.02`). Which town a point belongs to comes from the shipped towns
  alone, so a renewed list keeps the id. One town is one place; neighbouring towns stay apart.
- `klangd` reads the list on the load's thread (up to 300 s the first time) and keeps the
  last one; `loadPlaces` reads it anew, so the weekly renewal happens, and whoever wants a
  current list finds one read from disk only (`loadKept`), or read over a day ago, renewed. Cancelling ends only the
  window's wait. Taking the yes back drops the list, and what a load then brings does nothing
  (`no-consent`, a failed one too), also if the yes is given again meanwhile; no further server
  is asked. A station on goes on. A station of the list comes back after a new `klangd`
  from the list on disk, however old.
- `RadioConsent.qml` explains what goes out and sets `radio-browser` (signal `agreed()`); the
  settings show it until agreed, then a switch to take it back.
- The demo answers with seven invented stations.

**Internet radio** (`Player::tune_live(radio)`, `tuneLive(id)`, #202; a station of the list:
`tune_listed(station, place)`, `status.on_air.origin` says `Listed`): the station plays without end and the queue waits at its second. `status.on_air`
(`onAir` in QML) is `{id, name, cover, home_page, state, title, song, why}` (and `station`,
`placeId`, and `tape`; in QML `held`, `behind`, `marks`); `song`, `next`
and `station` are empty (`airWaits`, shaped like `onAir`, is the station waiting under a mode), `position` counts the seconds heard of the connection (anew from each
`seek`), `length` is empty. `state`: `Connecting`, `Playing`, `Buffering`, `Retrying` (the connection is lost and
asked again), `Paused`, `Failed` (in QML in lower case). `title` is what the station names; `song` the library's song of the same
title and artist ("Artist - Title"), for the heart and the queue; one search at a time, then
for the newest title. `title`, `song` and `Event::Title` are those of the place heard, not of
what arrives; `Event::Title` for each new title, not for the same one after a reconnect.
- **The tape** (`tape.rs`). What the station sends goes into the cache folder (`radio-tape/`:
  files for the owner alone and without a name, so nothing is left, also after a crash), and a
  reader of it fills the engine. It holds the last 2 h, at most 1 GiB; older is dropped. It
  ends as the station is left or changed, a mode's sound takes its place, it fails, or
  `klangd` ends. Its seconds are those of arrival: what a connection sends at once is one
  instant, and the time without a connection is not on it.
- `status.on_air.tape` is `{from_s, held_s, behind_s, marks: [{at_s, title}]}`: the tape's
  second the oldest held is, seconds on tape,
  seconds behind live (0 while heard live), and where each title began, counted from the
  oldest held. In QML `held` (0 without a tape), `behind`, `marks: [{at, title}]` (not
  `from_s`).
- `seek(s)` goes to `s` seconds after the oldest held; within 2 s of the end, or past it, is
  live. It does not end a pause. A place chosen in a pause holds, however long the pause;
  what short pauses miss adds to `behind`.
- Pause (also the sleep timer's) keeps receiving; play goes on where it was. After 2 h of
  pause the reception ends; play then goes on from the oldest held, or from the place
  chosen meanwhile (live: what comes now), and receives anew. A
  pause while the station still loads brings it paused.
- A lost connection: the tape plays on as far as it reaches. A station that says no while the
  person is behind, or has tape left to hear, plays to the end of its tape, then fails; a
  decoder's error before that end reads the place anew (3 times at most, as below).
- `state` of a taped or untaped station: `Paused` goes first; then, while it is heard,
  `Playing`; else what the reception says (`Retrying` with its reason, `Failed` with the
  reason of a station gone and nothing left of its tape, `Buffering` while some is left or
  it sends; `Connecting`).
- Without a tape (no cache folder, or the disk takes no more: then only the newest 1 MiB is
  kept, in memory) nothing is held: `tape` is none, pause disconnects (also a pause during
  which the disk fills), play connects anew.
- A connection that is lost or never stands is asked again without end (`Retrying`);
  `status.on_air.why` says why (no connection, no answer in time, the HTTP status, ended),
  empty while all is well. After 3 tries in a row without 30 s of sound at a stretch,
  `Trouble` names the station and the reason, once until 30 s played.
- Failed: the station said no, klang cannot play it, or the engine's decoder lost its stream
  3 times without 30 s of sound. `Trouble` names it and why (also in `why`). It stays silent
  until `resume` or `tune_live`.
- `leave_live` (`leaveLive()`) leaves it: the queue plays on if it played before the station, is back paused if
  it was paused, else waits. `stop` leaves it waiting. Other music replaces the station, and a
  queue put on lays the waiting one aside.
- A mode's scene or ambience disconnects it once it sounds, and the tape ends; its end
  (`to_queue`, also as the window closes) connects anew.
- `skip`, `back` and "sleep after the song" do nothing; `follow` and queue edits change
  the waiting queue. While `status.onAir` is set there is no song to sleep after.
- No history, scrobble, mix or analysis. A station does not survive a quit.
- Without a window it plays on. It keeps `klangd` alive only while it sounds or buffers:
  connecting, retrying, paused and failed count as silence (15 minutes, `docs/SERVICE.md`);
  MPRIS still says it plays while it tries. A replaced `klangd` notes its id; the next one asks the server for the list and
  tunes in (else looks in the list), else it stays silent, with one line in the log. A mode's ambience or scene that
  is on by then, asked for by the window itself, keeps its place: the station waits under it
  and comes with `toQueue`. Music the person chooses meanwhile (a song, list, station, radio,
  jump, skip, back, stop) drops it; a pause does not. Under a mode only the window's next is
  such a choice; back and the media keys' next do nothing there.
- MPRIS, the panel and the media keys name a station that waits under an ambience, and one
  press of play brings it.
The demo's two stations play a made-up sound without a network, and are taped like any.

**In the window.** "Jetzt" and the miniplayer show the station's cover, the title (else its
name, two lines) and the name, the radio sign where it has no picture; a line says how it is, translated (`radio.js`; the player's reasons are
English), with "Try again" after a failure; "Live" and the time heard stand for the seek
line, without a knob, while nothing is held; back, next, shuffle and repeat are off; heart and "Add to the queue" come once the
library has the song. Held on tape, the line reaches from the oldest held to live instead
(`Seek.qml`): a mark with the title as tooltip where one began, arrows 5 s, the time behind
("−12:30", nothing while live) and "Live", which goes to the end and ends a pause.
"Back to the queue" (`leaveLive`), "Stop the station" with none waiting,
on "Jetzt" right under the state line, where the cover gives way so that it and the transport
are in sight without scrolling. Where Milkdrop is the chosen visualizer it runs on a station
too: the miniplayer shows it in the cover's place. "Jetzt" turns between cover and the chosen
visualizer (no lyrics), and offers all that need only the sound.
The sleep timer offers no "until the song ends". A mode that opens over it says that there is
no song of the library; a `queue` mode leaves it on, `song` and `ambience` modes start their
ambience over it, also while a station waits under a mode (the mode's bar brings that one, as
the media key does). No mode gets a place in a song from a station: "Linie" stands without
times, "Block" says that the album waits, and a tap on it leaves the station; Theke's greeting
names it. They say "is on" only while it is heard, else that it connects, is paused or has
failed (`radio.js`). The notice over a mode is a footer; per station it counts as seen once
closed or after 6 s.
While a station is on, the player's modes tab says it before a mode is opened: two groups,
"The station plays on" (`queue`, while the station runs; "Keeps the station" where it stands) above "Interrupts the station" (the
rest; all of them while it is paused or failed), in the order of `modes.yaml`
(`Coming.keeps`, which the window acts on too). Without the modes' ambience the `queue` modes
leave the station alone in every state and stand above; the `song` and `ambience` modes stand
below, as their scenes take its place. Wetter, Klangkarte, Lauschen, Funkpeilung, Schärfe,
Dirigent and Geiger sing as they open; the others there may stay silent until something is
chosen. Without a station one list; so is the list in the modes' bar. Under the pointer the
rows do not move, and a heading that may no longer hold is hidden until they do.
Tests: `tst_onair.qml`, `tst_rewind.qml`, `tst_ambience.qml`, `tst_modestab.qml`.

**Klangzauber** (`klang_dsp::magic`, in the chain after the compressor, before upmix and
limiter): four fixed sounds over all klang plays. Settings `dsp.magic.variant` (`"room"`,
`"hall"`, `"old-record"`, `"dream"`, or null: off) and one amount 0 to 1 per variant
(`dsp.magic.room`, `.hall`, `.old-record`, `.dream`; default 0.5), whatever the output
device. Off or at 0 no bit changes. The loudness stays about the same (a follower, settling
within seconds; it holds in silence, follows much quieter music after 3 s and another
variant at once), no latency. Pause, stop and a song's end: the tail rings out (below -80 dB
the engine rests again); a seek or another song only cuts what goes in; a card following
rates fades a tail out in 0.3 s and changes, so no song waits longer for it. A change of the
output's rate or layout cuts it. The page
`MagicPage.qml` (words in `magic.js`): a card per variant, "Off", one slider; reached by the
button beside the song (`HeadKeys.qml`, marked while on), the equalizer card of the settings
and the palette. Tests: `engine/src/behaviour/magic.rs`, `dsp/src/magic/tests.rs`,
`tst_magic.qml`.

**Equalizer per output device** (setting `eq-per-device`, default true; `core/device.rs`):
`dsp.eq` and `dsp.preamp-db` are what is heard, `eq-device` says which device that belongs to,
`device-eqs` keeps them for each device: `{<key>: {preamp-db, eq}}`, never removed. Another
device open (chosen, unplugged, plugged in again) brings its own; one never heard takes what is
there. A change is kept under `eq-device` by the save that writes it; one made without a player
stays with that device. While it is not known what is open, `eq-device` is absent and `eq-left`
names the last one: a change then is kept where that one returns and dropped where another does.
With the setting off both are absent. Off: one sound for all, what was kept stays. The key is
the open device's cpal id (`status.output.id`, e.g. `alsa:front:CARD=…,DEV=0`: by the card's
name, so the same after a restart or replug; two cards of one name may swap). Behind
`alsa:default`, `alsa:pipewire` and `alsa:pulse` the sound server is asked with `pactl`
(`engine/src/output/sinks.rs`): `sink:<name>` or `sink:<name>:<active port>`, so speakers and a
headphone jack differ; `pactl subscribe` tells of changes, gathered for 300 ms. It runs only
while such a device is open and the setting is on. A question that fails or takes over 3 s
leaves the device unknown and is asked again after 1 s, 2 s … 30 s; so is a `subscribe` that
does not start. Without `pactl`, or with none of the first three answered, the device goes by
its own id (asking goes on if `pactl` is there). A card chosen by itself and the same card
behind the server are two entries. The window has `status.eqFor` (`{id, name}` or null) for the
line under the switch (`EqDeviceRow.qml`, `tst_eq_device.qml`), which also says when the device
is not known, or was never. A profile chosen for a device no longer there is said to be dropped.
Where `eq-device` changes, the player tells `Event::DeviceSound` and the service saves. In the
window another device (not an unknown one) ends a drag, a held key, an open list and "Undo".
Every change the window makes to the equalizer or preamp goes as `Command::SetSound {device,
changes}` (`setSound`): the device the action began on (press, click, chosen file) and what
belongs together in one piece. The service takes all or nothing, and nothing where `eq-device`
(else `eq-left`) is another; its answer shows what holds. `SetSetting` (command line) is for the
device there now.

**Headphone profiles** (OPRA, #292; `klang-opra`, `library/headphones.rs`). Only with `opra:
true` (off): then `https://opra.roonlabs.net/database_v1.jsonl` (the mirror OPRA's readers are
asked to use; 12.6 MB, 1.2 MB as sent) is loaded at the first search and kept as
`headphones-1.yaml` in the cache; renewed when a search finds it over 30 days old; an old one
stands when that fails or brings under half as many, and asking waits a day then. More than
64 MiB unpacked is refused. The User-Agent is `klang/<version>`; what is typed stays here (the
search is klang's own, `find.rs`: typos, half words, any order, "hd70" for "HD 70"). Taking
the yes back removes the list from disk and memory; so does a start without it. A profile has
its author, `details` (who measured, target curve), preamp and bands; peaks and shelves are
taken (as from a profile file), the first 10 (OPRA lists them by weight), and the rest is said.
Applying one is a `setSound` with `dsp.eq.bands`, `dsp.preamp-db`, `dsp.eq.enabled` and
`eq-profile`, the name ("Vendor Model · Author (details)"), kept per device and dropped by any
change of bands or preamp that does not name one; "Undo" brings it back, and is gone once bands
or preamp are changed by hand. Searches that wait while the list is fetched share that one
request and its failure; after a failure typing asks no more, only "Try again", Enter or opening
the search. The window shows
OPRA, its licence (CC BY-SA 4.0) and the author beside the list and under the equalizer, each with a button to OPRA on GitHub. The
demo answers with the client's invented headphones. Tests: `klang-opra`, `headphones/tests.rs`,
`core/tests/headphones.rs`, `tst_eq_opra.qml`.

**Settings page**: "Equalizer" is a card of its own (`EqEditor.qml`, `EqGraph.qml`, `eq.js`): switch, up to 10 bands as handles on the frequency response (drag: frequency and gain; Tab reaches each, arrows move it, Shift in larger steps, `+`/`-` change Q, Delete removes it), the chosen band's values as fields, presets (Neutral, More bass, More treble, Voice, Quiet listening; "Undo" brings back what they replaced until the next change of bands or preamp), "Profile from file …" takes a headphone profile (`ParametricEQ.txt`, `dsp/src/eq/file.rs`: `Preamp:` and `Filter n: ON PK|LSC|LS|HSC|HS Fc … Hz Gain … dB Q …`, a shelf also without Q, `OFF` passed over): it replaces bands and preamp, switches the EQ on, and "Undo" brings all three back. Refused with a reason: unreadable, over 64 KiB, no filter on, more than 10, another kind, a broken line. Values beyond the editor's limits (and a preamp outside −30 to +6 dB, the range of the preamp slider, which shows the value beside it) are limited and said; where that would make the curve plus preamp peak higher than the profile's, the preamp is lowered by as much, down to −30 dB, and said, also where that is not enough (also for OPRA's profiles). The window reads the file itself (`eqFile(path)`); nothing is fetched. "Find a profile …" (`HeadphoneSearch.qml`, `HeadphoneHit.qml`, `OpraCredit.qml`) asks the yes, then searches as one types; "Preview" draws a profile's curve, "Apply" takes it for the device there when it was chosen ("Headphone profiles" above), and a switch there takes the yes back. A hint if the curve plus preamp goes above 0 dB with the limiter off. Moving a band sets `dsp.eq.bands` at most every 100 ms. "Output device" (`OutputRow.qml`, `outputs.js`) offers the default device (`output.device` null) and `outputs`, never `alsa:null`; the song plays on there at once. Below it "Exclusive" (`ExclusiveRow.qml`, `output.sharing`): a switch, shown for a device with `exclusive` or while it is on; it says the rate and format once open alone, and why not otherwise, with "Open again" (`reopenOutput`). Test: `tst_exclusive.qml`. While klang plays elsewhere than chosen (`status.output`) the row says where; once the chosen one is listed again it offers "Back to <name>"; with no output open it says so and offers "Open again". "Applies after Connect" only without a player (`connection.player`), not merely without Navidrome. Test: `tst_eq.qml`, `tst_settings.qml`.

**Sound** (all modes share it, settings page): ReplayGain (`loudness`: `off`, `track`,
`album` or `smart` (default); a missing value of one kind is stood in for by the other.
`smart` takes the album's value for a song whose neighbour before or after it in the queue
belongs to it as for gapless transitions, else the track's. It is decided as the song is
placed; what waits to begin is decided again when the queue changes, what has begun keeps
its value until the setting changes, also when an undo or a queue taken up again goes on
with it while it still sounds. A mode's parts get the track's, but the queue's own song. Limit: the first song
keeps the track's value where its neighbour is only seen later: track numbers missing, a
track missing (1, 3, 4), or the neighbour added while it already plays), EQ, compressor, width,
crossfeed, listen on speakers or headphones (binaural), Klangzauber (below), upmix to 2.1–7.1, limiter. **Haptics**: buttplug.io via Intiface follows
`level`/`beats`.

## On the session bus

klang is an MPRIS player (`org.mpris.MediaPlayer2.klang`; a second one
`….instance<pid>`): media keys, Plasma's media controls and `playerctl` play, pause, skip, go
back, stop, seek and set the volume. `Rate` is the tempo (0.5 to 2, writable, 0 pauses)
where it can be changed, else 1 with the same ends. It tells title, artist, album, length and cover of the
song heard, or of the one the silent queue waits at (then `Stopped`, and nothing to seek in). While a mode's scene
sings, its loudest voice is named and only play, pause, stop and volume work. An internet
radio is named by its title (without one by its name), the artist is its name, with its
cover; no next or previous. Held on tape, its position is the second of the tape, with no
length, and it can be sought (a step past the end is live); else no seek. Runs of
`tools/headless.sh` stay off the owner's bus; `KLANG_BUS=<address>` puts them on another.

### Notification

When a new song of the queue begins while the window is not the active one
(`setWindowActive`), klang calls `org.freedesktop.Notifications.Notify` (app name `klang`,
5 s, the hint `transient`, so songs do not fill the history; the previous song's notice is
closed first and the new one replaces none, since Plasma updates an expired notice silently): title, then "artist · album", the cover as icon if its
file is on disk (never downloaded for this). Not on a seek, pause, resume or a repeat-one
replay, nor when the same song follows itself; yes on another song and on a song after a stop
(it is the song that sounds that counts, not the queue entry, which moves earlier). Not for a mode's voices. Setting `notify` (default `true`, "Meldung bei neuem Song"
on the settings page). Each new title of an internet radio is told under the same rules (not one of its last 10
titles again, and at most one in 20 s: of those that came meanwhile the last, if the
station still sounds with it):
title, then the station's name; a `Trouble` is not. No bus or no notification server:
nothing, quietly. The `desktop-entry` hint names the package's `org.shrippen.klang.desktop`.

Once per run of `klangd`, 2 s after the window was closed, if a song is heard then (a mode's
scene has blended back to the queue by then): "klang plays on" / "klang spielt weiter" and that
the symbol in the panel opens the miniplayer and quits klang; German or English by the locale, no
picture, no song's notice closes it. Not while paused or silent, not if a window came back
within the 2 s, not on "Quit"; `notify` switches it off too.

While the miniplayer alone is open neither notice comes, and closing it is not klang's parting,
also after the big window was closed beside it. With both open the big window counts.

## When things fail

- **No server set up** (a first start): the player shows a greeting instead of its cards
  (`Welcome.qml`: address, user, password, "Connect", a way to the settings; the rows are the
  settings page's own). It stays while a server is tried out and goes once Navidrome answered;
  a server that is only away is no first start. "Navidrome is not set up" shows on no
  banner; loads fail with it, which `LoadState` and the miniplayer show as "No server yet",
  and no queue is asked of a server. Tab shortcuts and the command palette are off
  meanwhile. Test: `tst_firstrun.qml`.
- **No key store** (no `org.freedesktop.secrets`, or it stays locked): the settings file
  holds, the secrets are missing, and the person reads that the password needs KWallet, GNOME
  Keyring or the like; the password and token fields say a typed one may hold only until
  klang ends. It is kept in memory, never in a file; once the store opens, the next change or
  "Connect" stores it, and until then `trouble` says so. A field left unchanged sends nothing.
- **"Connect" (`reconnect()`) reads the settings file and the key store anew** and tells
  `settings`. What was changed in the window and is not saved wins and is saved then; all else
  is as the file and the store have it. Address, user and password (AudioMuse-AI: address and
  token) go together, as an account: where the window's is another than the file's, all of it
  is as the window showed it, an empty password too; one typed where no address was shown (file
  not read) is dropped. A typed field emptied again counts as not typed and deletes nothing.
  With the store shut the secret known for the same account holds. An address or user changed
  leaves the stored secret with the earlier account until one is stored for the new: the file says
  whose it is (`password-of`, `token-of`), and it is neither shown nor sent until that account
  is set again or a new one is typed. The store may ask the person first: `connection` says
  `checking` meanwhile, and what is set is saved once it answers (`klangd` ended before that: lost). `settings.read` counts the
  readings; the fields then show what was read, except one being typed in (`SentField.qml`). A file that is not readable now changes no
  setting. Test: `core/tests/reread.rs`.
- **The settings file** is `read`, `held` (a secret in it and no key store: its settings hold,
  nothing is written) or `unread` (a mistake in it: the defaults stand, after a "Connect" the
  settings of before; nothing is written);
  `connection.file` carries the last two with their path. Only `unread` turns a missing
  address into the problem `unread`; else it is a first start, greeted.
- **Why nothing loads** is in `trouble`: the server's reason or the key store's, or that the
  file is not read; told after every check, and a saved change leaves it there. A save that
  failed is said before the server's reason and taken back by the next that works. A later message takes its place until then,
  also the engine's, such as "no sound device" at a start without one. `troubles.js` words it
  for the banner, `LoadState`, Theke and Haut.
- **The banner** shows `trouble`, and beside it always the file's sentence while the file is
  not written. Closed, it stays closed on the pages and windows opened after; one already open
  elsewhere stays. It comes back when a trouble is told again or there are other words. Test:
  `every_start_names_why_nothing_loads`, `tst_firstrun.qml`, `tst_modes_theke.qml`,
  `the_same_trouble_told_again_is_heard`.
- **No sound device** at the start: the player opens all the same, silent, and asks as after
  a loss (the chosen device, then the default). One that comes later is taken by "Open
  again" or by choosing it in the settings; it is not noticed by itself. Only where there is
  no device does the sentence say so; other failures keep their reason. `klang-cli play` ends
  with the reason and code 1 instead. Test: `crates/engine/tests/no_device.rs`.
- A song that cannot be downloaded or played is reported in `trouble` (event `Failed`).
- Each song is downloaded once however many ask (`crates/player/src/cache.rs`). A file
  being written has a marker `<file>.loading` beside it: trimming leaves it, one found at
  start (a crash) is deleted, a failed download leaves neither.
- A download that breaks after the song began (see Play) fails that song like one that
  cannot be played; the cache drops the half file.
- A voice whose cached file will not play is fetched again quietly; fresh and still
  unplayable it is reported and left out.

## Opening a mode

Each mode's `opens` in `modes.yaml` says what is heard as it opens (`ShellWindow`). With
nothing playing (silence, the music paused, or either before the mode one comes from) every mode
begins with its ambience.

| `opens` | A song plays, or waits under a mode's ambience or scene | Modes |
|---|---|---|
| `queue` | Song and queue (or internet radio) go on until one chooses something in the mode; a waiting queue comes back by `toQueue(1.5)`, paused if the person paused under the mode. | linie, theke, block, garten, haut, puls, deck, bruecke, bonsai, bohrkern, satz, haiku, tusche, bildhoeren, sternbild, fahrzeit, dieeine, globus |
| `song` | The song is the mode's first voice (`ModePage.carried`), the queue waits: the first `scene` names it, so it plays on without a restart. Under an ambience: `toQueue(1.5)` first; paused there: the ambience. If the song ends before the scene is ready, the next one is taken along (its neighbours are chance unless the catalog happens to hold it). | atemzug, lauschen, schaerfe, webstuhl, dirigent, pendel |
| `ambience` | The ambience. | wetter, fenster, feuer, klangkarte, treppenhaus, flur, funkpeilung, ouija, warp, echolot, geiger |

A `song` mode asks its catalog with the song in it (`askCatalog`); unknown to AudioMuse it is
still the first voice, among neighbours of a random song. Without a catalog it
just plays on. Lauschen faces it, Schärfe has it in focus, Webstuhl's first thread and
Pendelwelle hold it alone until one weaves or swings, Atemzug leaves it unchanged until the
first breath. Satz lets its sentence drift, and so changes the queue, only once one has turned
a word or played from it.

The mode a window opens in takes nothing along: the music goes on as before.

## Getting around

No toolbar, no side menu. Every mode is listed in the player's tab "Modes"; a gear beside the
tabs (every tab, narrow and wide) opens the settings.

A mode fills the window. Its bar (`ModeBar.qml`, at the top) has: back to the player, every
other mode (a list, the open one marked), the song, pause/play, volume, "The idea", settings.
Under an ambience with a song waiting, pause/play is "Play": `toQueue(1.5)` and `resume()`, the
music goes on inside the mode; with nothing waiting it pauses the ambience.
It shows for 3 s when the page opens, then when the pointer or a finger comes near the top
edge and on Esc or F10 (focus on back; Esc again goes to the player); 2.5 s after the last of
these it goes, unless the pointer or the focus is on it or its list or the idea is open. While
a mouse button is held on the mode it is away. A mode the pointer plays, or with what one
watches at the top (`byPointer: true` on its `ModePage`: Geiger, Ouija, Ink, Weather, Constellation,
Bridge, Radio direction finder, Pulse, Journey time, Line, Bonsai, Tenement, Globe), gets it by mouse or
finger only at the very edge. What a mode says at its top starts at `headRoom`, below the bar. A mode that uses Esc keeps it (F10 brings the bar there too), except with the focus on the bar. A
click or Tab never takes the keys from the mode for good. Narrow, the song's title goes first,
then the buttons' names. Ctrl+Right/Left, Ctrl+Up/Down and Ctrl+, work in a mode as in the player.

The settings lie over the page one came from: their back button or Esc returns there. Last on
them: "Quit klang".

**The head in "Jetzt".** Beside the song's name (`HeadKeys.qml`), what is used most first: heart,
cover/lyrics/visualizer (`read`), booklet (wide window), "add" (a station's song), sleep timer,
tempo (where it can be changed). More than three stand in two rows, so the name keeps the room.
Test: `tst_head.qml`.

**Running names** (`KanteRunningText`, in `NowLine`: "Jetzt", the miniplayer and the modes that
show `NowLine`). A title or "artist · album" too long for its place runs to its end and back,
eased, waiting 2.5 s at either end, with a soft edge (hard with Qt's software renderer); title
and artist take turns, the title first with every song. Its beginning is shown first, also of a
name written right to left; a line break counts as a space. A title of two lines runs, in one,
only where the two would cut it. It
stands under the pointer or a finger, scrolled out of sight and in a hidden window; with reduced
motion it is cut with "…" as before and the tooltip has it whole. Standing or waiting it draws
no frames. Test: `tst_running.qml`.

**Length or time left.** A click (Space, Enter) on the length beside the seek line, in "Jetzt"
and the miniplayer, shows the time left ("−3:00") and back; kept as the setting `time-left`.
The time left is clock time: at 150 % tempo three minutes of song are "−2:00". Not for an
internet radio ("Live") or a length not known. Test: `tst_seek.qml`.

Every view scrolls as KDE's programs do (`Wheel.qml`; test `tst_wheel.qml`): a wheel notch is
the system's lines, a mouse drag does not scroll, touch does, Ctrl or Shift and the wheel scroll
a page. Over a slider, drop-down or number field on a scrolling page the wheel scrolls the page
and changes nothing (the desktop's style would turn them; Kante's `KanteComboBox` and `KanteSpinBox` say no); on the
player's volume it sets the volume. Rows that go sideways (kept filters, woodpile, platform,
Line's map) are turned sideways by the wheel (`SideWheel.qml`). Exceptions: the modes Satz,
Die Eine, Bohrkern and Garten use Kante's scroll area (its own glide, no finger scrolling, no
paging with Ctrl or Shift), and the command palette's list is Kante's own.

## One window

The window keeps what it remembers (last mode, visualizer, lyrics lines, album filters, Milkdrop's choices,
what modes keep) in `window.conf` beside `settings.yaml` (`$XDG_CONFIG_HOME/klang`, else
`~/.config/klang`; an empty or relative value counts as unset), the demo in `window-demo.conf`
(`crates/ui/src/memory.rs`; tests `tst_memory.qml`, `memory/tests.rs`). `KlangApp.memoryFile`
names it; every QML `Settings` takes it as `location`. Coming from a build before 0.1:
`tools/migrate-0.1.py`, which `start.sh` runs (it names favourites by content where the preset is
still there).

klang opens once: starting it again raises the open window and ends. The demo counts for itself. The player runs in
`klangd`, which the window starts (`docs/SERVICE.md`). Closing the window keeps the music
playing. klang ends on "Quit" (`quit()`: the settings' button, Ctrl+Q, the command
palette, the desktop's media controls, the symbol in the panel) or after 15 minutes of
silence with no window open.

After a new build, the next window opened while none is open replaces the running `klangd`:
a song that was heard goes on after a short gap, with its sleep timer (not in the demo, which
keeps no queue); so does an internet radio. A window that meets an older
`klangd` of another protocol version replaces it the same way, also without a new build; one
that meets a newer one leaves it and says how to go on (`docs/SERVICE.md`).

While klang runs it has a symbol in the panel (klang's own icons, playing and paused, written at
`klangd`'s start to `icons` in the cache folder; the theme's if that fails): its tooltip names the song; a left click opens
or closes the miniplayer (also beside the big window), a middle click plays or
pauses. Its menu, German or English by the locale: the song, open the window, pause or play,
next, previous, quit. Without a panel klang runs as ever.

### Miniplayer

The window program as `klang --mini` (`--at x,y`: the click): cover, title, artist, a plain
seek line, back, play/pause, next, volume, heart, sleep timer, and "Open the window"; with
nothing on only "Nothing on" ("No server yet" without a server) and that button. It is shown once whole: after the first status,
with the cover (waited for 300 ms at most), after 1.5 s in any case, and fades in (reduced
motion: at once). With an internet radio it shows the station as "Jetzt" does (above). While a song is on its size stays: two title lines are held, the sleep
timer's rest stands beside its button, trouble lies over the card, and a moment without a song
does not show. It sits in the corner beside the click (without one: bottom right). On Wayland
it is a layer surface (`layer-shell-qt`, optional) on the screen the compositor takes as
active, the pointer's; elsewhere a small frameless window on the click's screen, else the
primary one. It wears the style chosen in the settings and knows the player's keys for play,
next, back and volume. It closes on Esc, on a second click on the symbol and when it loses the
focus (it stays hidden 400 ms, so the click that took the focus does not open it again).

One window program holds the big window, the miniplayer, or both (`Windows.qml`). With the big
window open, closing the miniplayer closes only that; "Open the window" brings the big one to
the front; closing the big window keeps the miniplayer (a mode's scene blends back to the
queue). "Open the window", the menu's entry, MPRIS "Raise" and a second start of klang bring
the big window and close the miniplayer. Tests: `tst_mini.qml`, `tst_mini_windows.qml`.

## Look

Settings → Look → Style: System, Kante, Kante Light (Kante's shapes in the desktop's colours) or
Own. The choice is `theme.style` (below; one unknown shows as Kante and stays as written). Own is Kante in the person's colours,
`theme` in the settings file, applied at once in the big window and the miniplayer:

| Key | Values (first: default) |
|---|---|
| `theme.style` | `system`, `kante` (default), `kante-light`, `own` |
| `theme.brightness` | `dark`, `light`; holds whatever the desktop's scheme is |
| `theme.accent` | `yellow`, `orange`, `red`, `violet`, `blue`, `turquoise`, `green` (Kante's; one unknown shows Kante's own) |
| `theme.tone` | `warm`, `neutral`, `cool`, `green`: tints the surfaces |
| `theme.from` | `chosen`, `cover`: the accent is the cover's strong colour (of what the player's card shows), fading to the next; at once with reduced motion or no window to be seen. A grey, black, white or missing cover, and nothing on: `theme.accent`. Until the next cover is known the colour before stays, at most 4 s (`OwnTheme.qml`, `CoverAccent.qml`) |
| `theme.scheme` | "" (none), `catppuccin-mocha`, `catppuccin-latte`, `nord`, `tokyo-night`, `dracula`, `solarized-dark`, `solarized-light` (`theme.js`, official palettes) |

"Colour scheme" fills brightness and accent and sets `theme.scheme`, whose grounds and text
colours klang lays over Kante's roles (moved in lightness only where they would not read, the
signal colours too);
`theme.tone` rests meanwhile. Choosing a brightness or tone ends the scheme; the accent stays
free. A scheme of the other brightness, or one unknown, is not worn.

An unknown value or a `theme` that is no map reads as the default. The player's card takes on
its cover's colour only as far as what stands on it stays readable, by the same rule in every
style: text, muted and accent text 4.5:1 and the accent's fill, or as much as the untinted card
gives where that is less. In System and Kante Light the cover is mixed into the card as it is
seen (the desktop's card is a sheer film of the text's colour).
Kante moves an accent in lightness where it would not read. Modes with colours of their own and
the visualizers keep them. Test: `tst_own_theme.qml`.

## Frame rate

Settings → Look → "Frames per second": 30, 60 (default), 120 or "Screen", the setting
`frame-rate` (`"30"`, `"60"`, `"120"`, `"screen"`; missing or unknown: 60), at once. It holds
for what draws in 3D (Linie's ride, the globe) and for Milkdrop, not for the other modes.
Never more pictures than that; on a screen whose rate the value does not divide (60 on
144 Hz) they fall on the nearest refresh, and a rate within 3 % of the screen's takes every
one (60 on 59.94 Hz). Between two pictures the scene is neither stepped nor drawn. Motion
goes by the time that passed, so it is as fast at 30 as at 120; Milkdrop presets that move a
step each picture (`zoom`, `decay`, …) without reading `fps` move with the rate, as in
MilkDrop. Presets read the rate as `fps`; a change of the setting begins Milkdrop's picture
anew, as does a screen with another rate; in a pause only once it plays again. A 3D scene's quality is chosen by what a picture may take: 60 % of the time to the next
one, at most 80 % of a refresh, so the window keeps its rate. Rule: `stage/pace.rs`.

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
A track may be a file still being written (`Track::growing`): it starts once the first
bytes are there, waits (silent) when decoding catches up with the download, and seeks only
once the file is complete: a start point above 0 (also a smart mix's entry) waits for all of
it.

**A plan's tempo keeps the pitch.** While a curve of a mix plan plays a song faster or
slower, the song goes through the tempo's stretcher (`engine/src/stage/bend.rs`): the deck is
read as it is, ahead by what the stretcher holds, and the curve is given to it that much
early, so beats, `position`, events and `AfterEnd`/`BeforeEnd` count what is heard. A song
that goes into it or out of it while heard fades over 20 ms, at most 5 ms times the tempo off
its beat; the incoming song starts on its entry. A plan at normal tempo leaves the music bit
for bit. Four stretchers are made with the stage (an outgoing and an incoming song, and a mix
still fading); with none free, or a deck too empty to fill one, the song is read faster or
slower, pitch and all, until there is one. A seek leaves the stretcher; at a change of output
rate a new one goes on with what was not heard yet, converted: no gap, the pitch stays. The
up to 5 ms the joins leave between `position` and the deck are given up at 1 ms a second, so
the position never jumps.

AAC-LC is decoded by symphonia. HE-AAC (v1, v2) and more than two channels need the
system's `libfdk-aac.so.2` (`engine/src/fdk.rs`, loaded if there); AAC at a core rate of
24 kHz or less goes to it too, as HE-AAC in ADTS or in an M4A whose header begins with
AAC-LC (SBR implicit or appended) may not show before. Without the library such music plays
its core only (half the rate, HE-AAC v2 in mono), and a file whose header begins with SBR
(M4A) fails with a reason that names the library. Tests that need it print `SKIPPED`
without it.
A library without SBR decoder (Fedora's `fdk-aac-free`; `aacDecoder_GetLibInfo` lists no
`FDK_SBRDEC`) plays such music at half the rate, without highs, HE-AAC v2 in mono. The first
such track then gives one `trouble` while `klangd` runs, also over reconnects, in the window
in German or English; so does music that plays its core only for want of any library. Such a
track is ADTS with a core of 24 kHz or less, or an M4A or MKA whose header names SBR (at its
start or appended) or a lower rate than the file does. One that names AAC-LC and the file's
own rate gives no notice, though SBR may be implicit: slow AAC-LC audiobooks are common,
such HE-AAC is rare, and a false notice would use up the only one. ADTS that slow does give
it, plain AAC-LC or not.

A track may instead be a **stream** (`Track::stream`, `klang_engine::Stream`), a source
without end that someone fills: `connect(content type)` per connection, `push(bytes)`,
`ended()`, `failed(why)`; `unread()` says what no deck has read, and `keep_order()`, for a
filler that reads from a store and may be connections ahead, makes a deck begin with the
oldest connection not given up, not with the newest. A connection is complete once the next
is told, also with no byte yet (`connect("")`); one that does not open is given up. It keeps the newest 1 MiB in memory (a full buffer drops the oldest
and never holds up the filler). It opens with 32 KiB (4 s at 64 kbit/s, 0.8 s at 320); it
goes silent only once all it had is played, and on again with 3 s of audio (at least 32 KiB,
at most 256 KiB), so that a station too slow pauses seldom; meanwhile `status.waiting` is
true. It has no length, plays once, ignores seek and
start point; the position counts seconds heard. A new connection, also of another format, and
each title of a chained Ogg go on in the same source. Behind dropped bytes MP3 and AAC go
on at the next frame, Ogg at the next page. After 512 KiB without audio (an Ogg title whose
header was dropped, junk) MP3 and AAC are opened anew at what is there; where that does not
help the source fails with `klang_engine::STREAM_LOST`, and a new `Stream` on a new
connection does. One deck reads a stream: the newest; an older one ends with what it has
decoded. A heard Ogg stream under a new source id therefore fails at once with `STREAM_LOST`
(its header is past); MP3 and AAC play on. A stream decodes on a thread of its own, not in the decode pool: it may wait for
bytes that never come. Following the song's rate
(`Rates::Follow`), the card takes the rate of the first connection, however long that takes.
A paused stream goes on filling: who wants what is sent after a pause makes a new one.
The player's stations come this way, received by `klang-live` (not HLS, not
old Shoutcast servers that answer `ICY 200 OK`).

## The engine's output

`Config::sharing`, `Config::rates` and `Engine::set_output(device, sharing, rates, layout)`
take `Sharing::Shared` (`f32` at the device's rate; through the sound server where the id is
one of its devices, such as `default` or `pipewire`, while a card's own id is opened as it
is) or `Sharing::Exclusive`, and `Rates::Fixed` or `Rates::Follow`. The player asks for `Exclusive`
for the chosen device while `output.sharing` says so, never for the default one, also not
after a loss, and passes `output.rates` on.

**The song's rate** (`Follow`, exclusive only). Between two songs the card takes the next
file's rate, if it offers it exactly: only from silence, never mid-song. Not while anything
else sounds (a crossfade or smart mix, voices, a scene of several parts) nor for a loop; then
the song is converted. A song that follows one of another rate, or comes from silence, waits
while the card plays out and opens anew (about 0.1 s closed); after a fade of up to 0.5 s it
also waits for the old one to be gone (about three times the fade); over a longer fade it is
converted to its end. A rate unknown after 2 s, or a card that does not open at it, means
converting; such a rate is not tried again until the output is asked for anew. Events then
come as `Ended` of the old song, then `Started` of the new one.

**What that means for the player and the modes.** In the gap the engine's `status.playing` is
none. The player already names the coming song: as soon as the one before ends, and for a
song put over another, `status.song`, the queue, `position` (its start) and `length` (from the
library) are its; skip, stop and seek act on it. A queue that goes on from silence into a song
names it at once too, with the second it goes on at (`waits` is null from then on); a song
from its start comes with `Started`, a moment later than shared. Nothing is lined up
behind a song while another is on its way to take its place. A mode's scene never changes the
rate, but the song it
gives way to may begin after a gap: take `status` as it is and do not time anything by the
end of the song before.

`Exclusive` needs a card in the id (`front`, `sysdefault`, `hw`, `plughw`, `surround…`, with
`CARD=`; not `default`, `pipewire`, HDMI or S/PDIF). The engine opens `alsa:front:CARD=…,DEV=…`,
unconverted, in the best of `f32`, `i32`, `i24`, `i16` (TPDF dither for `i16`), at 48 kHz or
the offered rate nearest to it (following, the songs' from then on). Channels it lacks fall back to stereo, else to the fewest a
layout fills (3, 4, 6, 8); a card with none of these is refused. Before that it reserves the card
(`org.freedesktop.ReserveDevice1.Audio<n>` on the session bus, priority 10), so WirePlumber
lets go; without a session bus it opens unreserved, and one that ends takes nothing away. One who asks with a higher priority gets
it: the engine closes the card and reports `DeviceLost` with `Loss::TakenBack` (a vanished
device: `Loss::Gone`); the player then goes to the default device at once.

The buffer of a card open alone holds 48 ms (two periods, within what the card offers).

The sound server says yes a moment before it has closed the card, so a busy one is tried again
for up to 1 s. From one exclusive output to the next on the same card the reservation stays.
Given back, the card is left alone for 0.7 s: the server looks at it, and finds it broken if
someone opens it meanwhile. A card another program has open without reserving it (`aplay -D
hw:`) stays reserved until it is free, another asks with a higher priority, or klang ends:
given back while busy, the server would drop its output for every program. Changing from exclusive to shared so takes about 0.9 s of silence.

An output that does not open leaves the one before playing, if that is another device, or
was shared and was another wish: never a card alone that is asked for shared. Else a card
asked for alone is tried shared (as at the start), and last the default device (`held`
`Fallback`). `Event::OutputFailed` says why the first try failed, in words and as `denied:
Option<Denied>`; only with no default either is it `DeviceLost`.

At the start, where nothing opens, the engine runs without an output and reports
`DeviceLost`, so the same rules hold.

A lost device is asked for again; lost once more in a row, the default one is, and after
that none. In a row: no output opened since the last loss, or one that held less than 2 s
(`Status::openings` of the engine counts them, a change of rate between songs not among
them).
After `TakenBack` the card is
not asked for again until the person does (`reopen`, another device or sharing), not by a
change of layout either.

What is open: `status().output`,
`Opened { id, held, sharing, rate, format }`; the player keeps the reason as
`Status::not_alone`. `OutputDevice::alone` says whether a card can be asked for.

## Coming (rework, `ARCHITECTURE.md`)

What is still open stands under "Known deviations" in `ARCHITECTURE.md`. Update this
file with each step.

## Stations

The player's tab "Stations" (`StationsTab.qml`, `StationDial.qml`, names and places in `stations.js`): a knob with a pointer in a ring of detents, open below, grouped mixes, decades, moods; straight down is off. Drag round, wheel (a notch a detent, where the tab does not scroll), arrows, Home, End, or tap a detent or its name; it tunes 0.4 s after it rests. Enter and Space play or pause the station that runs, else tune at once. Other music turns it off. Names that would cover each other are left out (the chosen and the pointed one come first; its full name stands in the knob; decades are short, "90"). Tests: `tst_stations.qml`.

Under the dial (from 700 units wide: beside it) stand the stations kept from the globe
(`KeptList.qml`, only where there are any; a tap or Enter tunes in, on the one on it pauses or
goes on; the star or `S` drops; without the yes to Radio Browser a note, and none plays; tests
`tst_kept.qml`) and the internet radios (`RadioList.qml`):
cover, name, the one on marked with its title and state. Both lists are sorted by hand
(`SortGrip.qml`): the grip on a row is dragged, or opens "Move up" / "Move down" (Space, Enter;
the keys go with the row). Test: `tst_sort.qml`. A tap or Enter tunes in; on the one
on it pauses or goes on. They are asked for when the tab opens. The command palette lists them
as "Internet radio: <name>". Above the list: "Tuning …", or why a station did not start, until another one gets going or
another wish. The dial keeps its size on a low window; the tab scrolls, by wheel (which
then does not turn the dial), by finger and to what gets the focus.

## Globe

The mode "Globe" (`qml/modes/Globus.qml`, `GlobusRadio.qml` (what was wished against what
plays), `GlobusStage.qml`, the item `globe_item.cpp` with `atlas.rs`) shows the places of `loadPlaces` as lights on the night earth (`klang-buehne`'s
globe). Drag turns it (it glides on), wheel and two fingers zoom, a click or tap on a light
flies there. Where the person has moved it and it rests 0.8 s, the place under the crosshair
plays its first station (`loadPlace`, `tuneStation`); nothing plays before. The card says place
and station and goes to the next or previous station of the place. A station that does not
play (failed, or silent for 8 s) gives way to the next, once round the place; then the card says
so. A place given up, or whose station failed, is tried again by a click, Enter or Space. The place
wished for last counts, whatever older status still comes, also over a place still loading. Where the yes is taken back meanwhile,
the next ask shows `RadioConsent` again; a yes given in the settings takes the question away. A place known only as a country or region reads "…, exact place unknown". Where such an
area lies exactly on a town, the town comes first; a click there again, or Enter, changes over.
Keys: arrows turn, + and - zoom, Enter plays at once, Page Down and Page Up change the station,
Space pauses.

The side card (`GlobusPanel.qml`) is the way through the globe without seeing or pointing at it.
"Search", `/` or Ctrl+F opens it, Esc closes: with nothing typed every place, the busiest first,
else the places and stations `findPlaces` finds (commas count as spaces, 100 characters at most;
Enter before the answer takes its first row). Choosing one flies there and plays it; a paused
one goes on. One Tab
stop in the list; arrows, Page Up/Down, Home and End walk it, Enter or Space takes a row. "All
stations" on the card lists the place's stations with format and bit rate, the one on marked.
"Random place" or `Z` goes to another place, a town before an area. From 840 units wide the card
stands beside the globe, which moves over; below that it lies over it and goes once something is
chosen. Without Vulkan the side card is the whole page: one line above the list says how the
station is, and Esc in the search brings the mode's bar.

A star keeps a station (`KeepButton.qml`): on the card, on every station row of the side card,
and `S` (the station on the card, or the row the keys are on; Tab goes from a row to its star).
The kept ones lead the side card's list while nothing is typed; one that is gone says so, does
not play and leaves by its star. They also stand in the tab "Stations".

The first view is the middle of the computer's time zone; in the south the town
the zone is named after, if the list has it under that name (else 45° north of the zone's
longitude). Later it is the last view (kept by the window). The mode shows no notice that an internet
radio has no song. Without the yes to Radio Browser it asks first (`RadioConsent`). Silent, it sounds the hiss of a receiver. The
reduced-motion setting of the desktop stops glide, flight and breathing rings. Tests: `tst_globus.qml`,
`tst_globus_list.qml`, `tst_globus_wish.qml`, `tst_kept.qml`, `atlas/tests.rs`, `globe_test.rs` (a real window).

## Signal path

While something is heard and decoded, `status.path` is `{origin: "song" | "radio" | "mode",
file: {codec, samples: "int" | "float" | "lossy" | "unknown", bits, channels, rate},
transfer: {format: "original" | "opus" | "mp3", kbps}, volume, levelDb, changes: [name]}`,
else null. `file` is what arrived and was decoded, `transfer` what the server was asked for.
`changes` empty: the file's values reach the output (lossy: the decoder's). Decided in
`crates/player/src/path.rs` from what the engine reports (`Status::signal`), the settings and
the output. Names: `transcoded` (asked converted, or another codec, rate, depth or channels
than listed), `unknown`, `mode`, `channels` (mono, or folded to stereo), `precision` (above 24
bit integer or 32 bit float), `resampled`, `interpolated` (after a change of output rate, or a
mix that found no free stretcher), `tempo` (the tempo control, or a transition that changes a
song's tempo), `mixing`, `replaygain`, `fading`, `preamp`, `equalizer` (with
bands), `width`, `crossfeed`, `compressor`, `magic` (Klangzauber), `upmix`, `limiter` (it turned peaks of this song
down, also while still recovering from the song before; held until another song or a jump, or
until it is switched off; a peak in the few milliseconds of a change of song is not counted), `volume`, `sleep`, `shared` (a sound server: what it
does, klang does not know), `dither` (16-bit output), `rounded` (float file to a whole-number
output). So "unchanged" needs exclusive output at the file's rate, full volume and a neutral
chain; the limiter may be on. Not seen: a card's own mixer; the short glide after a setting
changes, and up to about 2 s of a compressor switched off.

In `NowTab` a badge beside the stars (`PathBadge.qml`, words in `signalpath.js`; on a station
its icon among the keys beside the name) says
"Unchanged", "Unchanged from decoder", "Changed" or, under a mode, "Mixed"; a tap, Enter or
Space opens a card with file, transfer, klang and output, a "≠" line per change. Test:
`tst_signalpath.qml`.
While `path` is null for a moment (a jump, a skip) the badge keeps the last one as long as a
song or station is named, at most 3 s.

Under a mode's voices the badge shows only where "Jetzt" shows the waiting song, and says
"Mixed"; without a song there is none.

## Booklet

In the wide window, "Now playing" has a "Booklet" button for the song on (`Booklet.qml`): its
artists, album, work and movement (classical), album artists, contributors by role, year and
decade, genres. Every name with an
id leads on in the side card (`ArtistView`, `AlbumView`; the decade: `DecadeView`, which loads
`years:1990:1999`). Narrow, there is no booklet. Test: `tst_booklet.qml`.
