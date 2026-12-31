# Radios of the world

| Call on `app` | What is heard |
|---|---|
| `loadPlaces()` | `places`: the places of the world's internet radios (below), `[{id, name, country, kind, lat, lon, stations}]`, the most stations first. `id` stays the same when the list is renewed; `name` is German for a German locale where the list knows it; `kind` `"town"` (a point: that town's) or `"area"` (only a country, state or region: `lat`, `lon` its middle); `stations` their number. Kind `places`, only the last one asked fills it. Without the setting `radio-browser` it is `failed` with `no-consent` (no `trouble`), and nothing goes out. |
| `loadKept()`, `keepStation(id)`, `dropStation(id)` | `kept`: the stations of the world's radios the person keeps, in the person's order (`orderKept`), else newest first, `[{id, kept, also?, ids, name, placeId, place, country, gone}]`, never an address. `also`: the other ids kept that are of this row; `orderKept` sends them behind `kept`, so they move with it. `ids`: the ids the list has the station under now (without a list, or `gone`: `kept`); one that plays is found by any of them. Two entries that are one station in the list are one row; dropping it drops those whose own id is of that station, and the one kept under the id asked. One that only another id leads there stays and then shows. The window knows the station on by `id`, `kept` or `ids`, and tunes a row by `kept`; so is the station left for the next `klangd`. `keepStation` takes a station of the list at hand by any of its ids (nothing without a list); `dropStation` takes `kept`, the id it is kept under, which after a renewal of the list may differ from `id`, the one it plays by now. `gone`: the list at hand has it no more. Without the setting `radio-browser` they are told as the file has them, none `gone`, and nothing goes out. `loadKept` reads the list on disk for them and asks nobody (without one, none is `gone`) and returns a load id (kind `kept`); the other two tell `kept` at once. What cannot be written does not change and is said (`trouble`). |
| `loadPlace(id)` | `place`: `{id, stations: [{id, name, tags, codec, bitrate, secure}]}`, never addresses; encrypted stations (`secure`) first, each half the busiest first. `failed` for an unknown id and as `loadPlaces` without consent. Kind `place`, only the last one asked fills it. |
| `findPlaces(text)` | `placeHits`: `{text, places: [id], stations: [{id, name, tags, codec, bitrate, secure, placeId}]}`, the places (by town or country) and stations (by name, genre, town or country) that hold every word of `text`, at most 50 of each, the busiest first; 100 characters of `text` are read. `empty` where nothing does; as `loadPlaces` without consent. Kind `findPlaces`, only the last one asked fills it. |
| `tuneStation(id)` | As `tuneLive`, for a station of `place`; `status.onAir` (and `airWaits`) then name it in `station` (its id) and its place in `placeId`, both null for a server's radio. Returns a load id (kind `tune`; `failed` for an unknown id, or `no-consent`). |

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
