# klang

An experimental music player for Linux with Navidrome as the library and AudioMuse-AI for
what sounds like what. No mode is the usual list; every mode is its own idea of listening
(sketches in `skizzen/`). The modes share one engine and one player.

How it is built: `ARCHITECTURE.md`. What the player offers a mode: `docs/PLAYER.md`.

`kopuz-beat` comes from `../kopuz-smartmix/beat` (path dependency).

## Start

```sh
./start.sh          # your library, from ~/.config/klang/settings.yaml
./start.sh demo     # the demo library, no server needed
```

## Try it on the command line

```sh
cargo run -p klang -- settings          # writes ~/.config/klang/settings.yaml
$EDITOR ~/.config/klang/settings.yaml   # Navidrome, AudioMuse-AI, output, haptics
cargo run -p klang -- check
cargo run -p klang -- play "artist or title"
cargo run -p klang -- describe "slow piano at night"
cargo run -p klang -- path "song a" "song b"
cargo run -p klang -- mix a.flac b.flac # smart mix of two local files, no server
cargo run -p klang -- devices
```

## A new mode

A mode implements `klang_player::Chooser` (what follows the current song) and draws
whatever it likes from `Player::status()`, `Player::events()` and `Player::levels()`.
The settings (output, sound, mix, haptics) are the same for every mode.
