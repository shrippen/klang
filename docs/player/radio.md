# Internet radio

| Call on `app` | What is heard |
|---|---|
| `loadRadios()` | `radios`: the internet radios the server keeps, `[{id, name, cover, homePage}]`, never their addresses. Returns a load id (kind `radios`). |
| `tuneLive(id)` | Plays the internet radio (below, "Internet radio"); the service asks the server for the list and takes the one with `id`. Returns a load id (kind `tune`; `failed` for an unknown id or without a server; a wish that failed is forgotten, it never starts later). The one on already goes on, also out of a pause. Only the last choice plays, as for `tune`. The stations tab and the command palette offer it. |
| `leaveLive()` | Leaves the internet radio for the queue. Nothing without one, or under a mode's scene over it. |

**Internet radio** (`Player::tune_live(radio)`, `tuneLive(id)`, #202; a station of the list:
`tune_listed(station, place)`, `status.on_air.origin` says `Listed`): the station plays without end and the queue waits at its second. `status.on_air` (the window's `onAir`, its fields in `status.md`)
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
