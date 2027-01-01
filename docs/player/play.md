# Playing

## Play

| Call on `app` | What is heard |
|---|---|
| `radio(what, id)` | A radio that stays near an album (`what` `"album"`) or an artist (`"artist"`). Returns a load id (`loaded`, kind `radio`; `empty` and `failed` as for any load). The first song of the album (of the artist: of their first album) plays now, cut, and goes to `begun` like what the person puts on (kind `radio`). After it come songs near the seeds, one seed after the other: the album's songs, or one song of each album in turn, up to 24. Without AudioMuse-AI the songs after are random. A radio taken up again from `begun` goes on after its song as `play(id)` does (the seeds are not kept). |
| `play(id)` | That song now, cut. Then songs that sound alike. |
| `playList(idsJson, fade, after)` | The songs in order, the first faded in over `fade` s (0 cuts). `after` is `"next"` (then alike songs) or `"stop"` (the last song plays to its own end, no transition, then silence). `[]` stops. |
| `queueList(idsJson)` | What follows the song playing now; it plays on undisturbed. |
| `fadeTo(id, fade)` | One song faded in; what follows sounds like it. |
| `playFrom(idsJson, at, after, guests)` | The songs are the queue, played from the one at index `at`, also out of a pause. `guests`: `"welcome"` lets the DJ (`docs/player/queue.md`, "The DJ") put songs between them; `"never"` for lists a mix or a mode chose (also with `after` `"stop"`). If that song cannot be found, nothing changes and `trouble` says why. Before `ready` it does nothing. For what the person puts on: left before its end, it goes to `begun`. A mode's own lists use `playList`. |
| Tapping a song | A tap on a song of an album, a playlist (its suggestions too), an artist's top songs, "Looking back" or "Listening history" is `playFrom` with the list from there; with the setting `tap-plays-one` (default false; settings, "Tapping a song") with that song alone (`songs.js`, `tap`). Either way `after` is `"next"`: alike songs follow. The buttons "Play", "Play all" still take the whole list; the search always plays one song; modes (Block, Satz …) keep their own way. |
| `undo()` | The queue the last `playFrom` (or radio, station) replaced plays again at its song and second, also out of a pause; the queue that replaced it is dropped, not laid aside, and the replaced one leaves `begun` if it was there. `repeat` stays off where a radio or station turned it off. Possible only while `status.undo` is not null: until the next `playFrom`, `takeUp`, `scene` or 30 s after the replace; nothing playing before means none. Also for a queue only looked into (heard under 30 s). `PlayerPage` shows the notice "Queue replaced" with the button "Undo" while it is. |
| `takeUp(id)`, `forget(id)` | A queue of `begun` plays on from its place, also out of a pause, and the one playing goes to `begun` in turn; or it is dropped. |
| `jump(key)`, `skip()`, `back()` | That entry of the queue, the next song (with smart mix from the next bar line or in a short blend, never a cut: "Next on the beat"), the one before (more than 3 s into a song, or with none before: its start). A new song also ends a pause; going to the start does not. |
| `pause()`, `resume()`, `stop()`, `seek(s)` | As named. `ModePage` already has pause/play and volume in its bar (`ModeBar`), `NowTab` the everyday controls, below them the volume (`VolumeRow`: mute, slider, wheel in steps of 5 %; only with a song) and the queue (under the headings "Up next" and "Later" while some songs are marked). `PlayerPage` has keys while it is on top: Space play/pause (`PlayKey.qml`, also in the miniplayer and Milkdrop's full screen; not in a text field; a focused button takes it, as does a focused chip, tab bar or row while the last input was Tab, arrows, Home or End, not a click or touch; a row without action never; the station dial always keeps it), Ctrl+Right/Left next/back, Ctrl+Up/Down volume by 5 %, Ctrl+1 to 5 the tabs (Now, Search, Albums, Stations, Modes; narrow, "Now playing" is "Now" where the five words do not fit), Ctrl+, the settings, Ctrl+Plus/Minus/0 the tempo (where it can be changed). The keyboard focus moves only off what another tab or a narrower window hides, never onto a control (the search field excepted): Space then pauses, Tab leads into the tab shown, and what was hidden has the focus back once seen, while it still exists (`bringKeys`). Ctrl+Q quits, on every page (`QuitKey.qml`, not only `PlayerPage`). Ctrl+K (or Ctrl+Shift+P) opens the command palette (`KanteCommandPalette` in `PlayerPage.qml`, commands and runner in `commands.js`; shortcuts shown in the UI language): type, every word must be in the German or English name; arrows move, Enter runs, Escape closes. It offers play/pause, next, back, volume, shuffle, repeat, the tempo (where it can be changed), the sleep timer, the tabs, "Looking back", the settings, every station ("Station: 90s", asked for when the palette first opens), every mode and "Quit", each through the call the button makes; with no match, one entry searches for the text. |
| `sleep(kind, minutes)` | The sleep timer. `kind`: `"off"`; `"after"` (`minutes` > 0): then the volume falls over 10 s and the music pauses; `"song"`: the song playing plays to its end and the music pauses there, no mix into the next one, which waits in the queue (`waits` is 0 there) and goes on with `resume()`. Once it has paused the music the timer is off; a new choice replaces it, a skip keeps it for the song then playing. At the song's end with nothing yet to follow (empty queue, or the chooser still asking), `resume()` plays the ended song again. `status.sleep` is `{kind: "off" \| "after" \| "song", left: seconds until the fade or null}`. `NowTab` has the menu (clock button) and shows what is left. |

An id the app has not seen yet is looked up in the library first (blocking). Ids the
library does not know are left out without a word: `play` and `playList` with none left stop the music, `fadeTo` does
nothing.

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

A song played now (`play`, `playFrom`, `jump`, `skip`, ...) begins while it is still downloading,
as soon as its first 256 KiB are there; it waits silently if playing catches up with the
download. Jumping inside it (`seek`, a resumed place) waits until the file is complete. What
follows is fetched whole first, so a smart mix may enter it anywhere.

Between songs the player mixes by itself: gapless, crossfade, or a beat-matched smart mix
(AudioMuse plan or one made here, `mix.mode`). Songs that follow each other on their album
(also over the end of a disc, or a gap in the track numbers where the library lists them one after the other) always join gapless, whatever `mix.mode` says. After a list come songs that sound alike
(radio with AudioMuse, shuffle without). The music ends (`status.song` empty) only when
the next song cannot be loaded or the radio has played all neighbours it knows.
