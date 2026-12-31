# The player in Rust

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
`status()`, `library()`, `devices()`, `connect_haptik(url)`, `haptics(Follow or Rest)` (at rest no device moves, whatever plays), `centre_head()`,
`head(wish)`, `head_now()` (`docs/player/status.md`, "The head").

A **chooser** decides what follows the queue (`Chooser::next(&Context) -> Option<Song>`):
`Radio` (AudioMuse neighbours), `Seeded` (neighbours of a set of seed songs in turn: radio from an album or artist), `Tuned` (a station: `Library::stations`, `station_pool`; `Player::tune(station, pool)` puts it on), `Path` (towards a goal), `Shuffle`, `Silence` (nothing).
A new one goes in `crates/player/src/chooser.rs`.

The **library** (`Player::library()`): `song`, `search` (`docs/player/search.md`, "Its own search"), `random`, `albums`, `album`, `artist`, `picks`,
`shelf`, `mark`, `similar`, `describe`, `path`, `scores`, `catalog`, `history`, `look_back`, `fetch`, `cover`, `cover_on_disk`,
`internet_radios` (the stations the server keeps, see `docs/player/radio.md`). A station's address can carry a password: it
stays in the player, never in a log, the status or on the socket.
