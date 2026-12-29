# klang

An experimental music player for Linux with Navidrome as the library and AudioMuse-AI for
what sounds like what. No mode is the usual list; every mode is its own idea of listening
(sketches in `skizzen/`). The modes share one engine and one player.

Besides the modes there is an everyday player (now playing, search, albums, playlists,
listening statistics) and a miniplayer; media keys work over MPRIS. Modes include weather,
fire, a garden, a sonar and a loom (`crates/ui/qml/modes/modes.yaml` lists them all).

How it is built: [ARCHITECTURE.md](ARCHITECTURE.md). What the player offers a mode:
[docs/PLAYER.md](docs/PLAYER.md).

## Requirements

Rust 1.95 or newer and Qt 6 with its shader tools (the build calls `/usr/lib/qt6/bin/qsb`,
where Arch puts it; elsewhere name it in `QSB`, on Fedora `QSB=/usr/lib64/qt6/bin/qsb`). A Navidrome server; AudioMuse-AI for similar songs, descriptions and
paths. The Vulkan headers (Arch: `vulkan-headers`). The Breeze
icons (Arch: `breeze-icons`, Fedora: `breeze-icon-theme`), also outside Plasma. The Secret Service key store (KWallet serves it). Optional: Intiface Central for
haptics.

Optional at run time: `layer-shell-qt`, to anchor the miniplayer beside the panel on Wayland;
`libfdk-aac.so.2` (Arch: `libfdk-aac`), for HE-AAC and AAC with more than two channels. klang
loads the system's library; it neither links nor ships it, and its licence is its own. Fedora's
`fdk-aac-free` has no SBR decoder (HE-AAC plays without highs, and klang says so): `fdk-aac` from
RPM Fusion nonfree has it.

The first build downloads Steam Audio (about 180 MB, for binaural hearing; needs `curl`
or `wget` and Clang) and links its `libphonon.so`. `cargo run`, `cargo test` and
`start.sh` find it; a binary started directly needs it on `LD_LIBRARY_PATH`, as
`tools/headless.sh` sets it.

On headphones klang can keep the music in the room while you turn your head, watched by a webcam
(settings, "Keep the music in the room"; off at first). It uses MediaPipe's face models (Google,
Apache-2.0, `crates/head/models`) on your computer; no picture is kept or sent.

## Start

```sh
./start.sh          # your library, from ~/.config/klang/settings.yaml
./start.sh demo     # the demo library, no server needed
```

The window (`klang-ui`) starts the service (`klangd`) that lies beside it. Closing the window
keeps the music playing; "Quit" (settings, Ctrl+Q) ends klang, as do 15 minutes of silence without a window.
The symbol in the panel opens a miniplayer (or the window, from its menu), pauses, skips and
quits.
`cargo run -p klang-ui` builds no `klangd`: use `start.sh`.

## Try it on the command line

```sh
cargo run -p klang -- settings          # writes ~/.config/klang/settings.yaml
$EDITOR ~/.config/klang/settings.yaml   # Navidrome, AudioMuse-AI, output, haptics
# The password and the token go to the system's key store, not the file: set them on the
# settings page, or type them into the file once (password: …) and klang moves them there.
cargo run -p klang -- check
cargo run -p klang -- play "artist or title"
cargo run -p klang -- describe "slow piano at night"
cargo run -p klang -- path "song a" "song b"
cargo run -p klang -- mix a.flac b.flac # smart mix of two local files, no server
cargo run -p klang -- devices
```

## Data by others

- Internet radios of the world: [Radio Browser](https://www.radio-browser.info), public domain,
  asked only with a yes in the settings.
- Town and region names, their places and German names: [GeoNames](https://www.geonames.org), licensed
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); cut down to what klang needs
  (`tools/radio-places.py`).
- Countries and states of the USA: [Natural Earth](https://www.naturalearthdata.com), public
  domain.
- The globe's coasts, borders, land and relief: Natural Earth, public domain
  (`tools/globe-map.py`).

## A new mode

A mode is a QML page that talks only to `app` (`KlangApp`): what it can play, read and
find is in `docs/PLAYER.md`, where its files go in `ARCHITECTURE.md`. The settings
(output, sound, mix, haptics) are the same for every mode.

## Develop

No CI: run `cargo test`, `cargo clippy --all-targets` and `tools/structure-check.py` locally.

## License

EUPL-1.2 (`Cargo.toml`).
