# Stations

| Call on `app` | What is heard |
|---|---|
| `loadStations()` | `stations`: the stations there are, `[{id, kind, songs?}]` in the dial's order (no names, QML gives them: `stations.js`). `id`: `mixed` (anything), `loved` (hearts, and songs with four or five stars on the best rated albums: the server has no list of rated songs), `fresh` (the 20 albums added last), `dusty` (songs played, last over 180 days ago, of the most played albums heard that long ago), `decade:1990` (by the song's year), `mood:calm`, `awake`, `dark`, `bright` (the lowest or highest 30 % of energy or valence, ranked among 200 random songs). `kind`: `mix`, `decade`, `mood`. A station with fewer than 15 songs is left out; moods need AudioMuse-AI and give no `songs` (a score is asked per song only when tuned). No genres, no internet radio (a later group). Kind `stations`, only the last one asked fills it. |
| `tune(id)` | The station plays without end: a song of it (not the one playing) is put on as by `radio` (it goes to `begun`, there as kind `radio`; taken up again, alike songs follow, not the station), then random songs of the station: none of the last half of the pool (at most 100), not the same artist twice in a row where another is there; a pool that is through is loaded anew. `status.station` names it until other music is chosen (`play`, `playList`, `playFrom`, `queueList`, `fadeTo`, `radio`, `takeUp`, `undo`; not by queue edits or `jump`); under a mode's scene it is null and comes back with the queue. It turns `repeat` off, as `radio` does. The station on already goes on with its song, also out of a pause. Not kept over a restart. Returns a load id (kind `tune`; `failed` for an unknown id, `empty` without songs; only the last choice plays: other music, a mode's scene or ambience, a radio or a stop asked for while it loads makes it `replaced`; the same holds for `radio`). |
| `orderRadios(ids)`, `orderKept(ids)` | The person's own order (`ids` is JSON `[id]`) of the server's internet radios (then `loadRadios` brings them so) and of the stations kept, by their `kept` (`kept` follows). Kept here, in `radio-order.yaml` (`server`, `kept`) in klang's data folder, not on the server. A station it does not name (a new one) comes below. One it names that is not listed (gone, another server) is passed over and keeps its place beside its neighbour through a move (at most 500 ids a list). A file that cannot be read, or with something else where a list belongs, is set aside. Until the first move the kept ones are newest first. What cannot be written is said (`trouble`), and the list shows the old order again. |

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
