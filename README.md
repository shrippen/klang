# klang

A music player for Linux that plays the library of your Navidrome server: an everyday player
and over 30 "modes", each its own idea of listening. The interface is in English or German,
after your system's language.

![klang playing a song](docs/shots/now-en.webp)

[Website](https://shrippen.github.io/klang/) · [Changes](CHANGELOG.md)

## Status

**klang is an early preview.** Expect rough edges, above all in the modes: they are experiments.

- Packaged for Arch Linux (x86_64) only.
- Tested on NVIDIA graphics only. AMD and Intel are untested.

## What it does

- **Everyday player:** now playing, search, albums, playlists, listening statistics, a booklet
  with a song's credits, lyrics where the server has them.
- **Keeps playing without a window**, as a service of its own (`klangd`). Miniplayer from the
  panel symbol, media keys and Plasma's media controls (MPRIS).
- **Modes:** among them Weather, Garden, Fire, Sound map, Sonar, Loom, Bonsai and Conductor
  ([all of them](crates/ui/qml/modes/modes.yaml)).
- **Transitions:** gapless, crossfade, or a mix on the beat ("Smart"). Albums in order stay
  gapless. ReplayGain per track or album, or "Smart": album value inside an album.
- **Headphone profiles:** find yours in the OPRA collection and take its equalizer settings.
- **Sound:** equalizer, compressor, crossfeed, upmix to 2.1 up to 7.1, a device for klang
  alone. Binaural hearing on headphones (Steam Audio) for the modes that place sounds around
  you, up to 48 kHz.
- **Head tracking** (off at first): on headphones the music stays in the room while you turn
  your head, watched by a webcam with MediaPipe's face models (Google, Apache-2.0,
  `crates/head/models`) on your computer; no picture is kept or sent. Switched, tried and
  centred under "Headphones" in the settings, or with the headphones button in the player.
- **DJ** (off by default): puts guest songs into your queue, in six modes.
- **Internet radios** kept on your Navidrome server, with the title the station names (no HLS).
- **Milkdrop** visualizer, also full screen. klang ships no presets; it can download a
  collection after asking.
- **Radio globe:** find radio stations of the world on a globe, search them, keep the good ones. Radio Browser is asked only
  after you agree; every station you listen to sees your IP address.

## What you need

- A **Navidrome** server.
- **AudioMuse-AI**, optional but used a lot: similar songs, search by description, paths from
  one song to another, mood stations, server mix plans and the analysis many modes live on.
  Without it those modes show little or nothing; after a list, songs are shuffled.
- A **Secret Service** key store for the password (KWallet or another one).
- Optional: `layer-shell-qt` (miniplayer beside the panel on Wayland), `libfdk-aac` (HE-AAC and
  AAC with more than two channels), `pipewire-alsa` (sound beside other programs),
  `pactl` from `libpulse` (an equalizer for each output behind the default device),
  [Intiface Central](https://intiface.com/central/) (haptics).

## Install (Arch Linux)

From the [AUR](https://aur.archlinux.org/packages/klang-bin), with an AUR helper such as `paru`
or `yay`; new versions then come with its updates:

```sh
paru -S klang-bin   # the finished package of the release
paru -S klang       # or: built on your computer, takes several minutes
```

Without the AUR, the package of the release:

```sh
curl -fL --remote-name-all "https://github.com/shrippen/klang/releases/download/v0.2.0/{klang-0.2.0-1-x86_64.pkg.tar.zst,SHA256SUMS}"
sha256sum -c SHA256SUMS
sudo pacman -U ./klang-0.2.0-1-x86_64.pkg.tar.zst
```

The package is not signed, so pacman takes it only as a file on your disk. Installed
this way it does not update itself; new versions are among the
[releases](https://github.com/shrippen/klang/releases).

## Build it yourself

Rust 1.95 or newer, Qt 6 with its shader tools, Clang, CMake, Git, curl, pkg-config, Python, the
headers of ALSA and Vulkan, Kirigami and the Breeze icons. The build looks for `/usr/lib/qt6/bin/qsb`; elsewhere name it in
`QSB` (Fedora: `QSB=/usr/lib64/qt6/bin/qsb`). The first build downloads Steam Audio from GitHub
(about 180 MB).

```sh
git clone https://github.com/shrippen/klang
cd klang
./start.sh
```

On Arch, `scripts/arch-package.sh <folder>` and then `makepkg` there builds the package of a
released tag.

## First start

1. Start **klang** from the application menu (or `klang`).
2. klang greets you: enter the address of your Navidrome server, user and password, then
   "Connect".
3. Optional: AudioMuse-AI's address and token, in the settings (Ctrl+,) under "Library".

Closing the window keeps the music playing. "Quit" (Ctrl+Q) ends klang, as do 15 minutes of
silence without a window.

## Privacy

klang has no telemetry, no account and no update check. It connects only to:

| Where | When | What it learns |
|---|---|---|
| Your Navidrome server | always | your requests, what you play (scrobbles, playback reports), the queue, the computer's name as `klang (<name>)` |
| Your AudioMuse-AI server | only with an address set | songs and search texts asked about |
| Internet radio stations | while you listen, and up to two hours of a pause; also servers a station or its playlist leads to | your IP address |
| `codeload.github.com` | only if you download Milkdrop presets and say yes | your IP address |
| Intiface Central | only with an address set | haptic commands |
| Radio Browser and the stations on the globe | only after you agree | your IP address |
| OPRA's list of headphone profiles (`opra.roonlabs.net`, Roon Labs, through Cloudflare) | only after you agree, when you search and it is over a month old | your IP address; not what you search for |

The password is sent to Navidrome as the Subsonic API does it, a salted checksum; over `http`
others in your network can read the traffic, so use `https` (the settings say so, and offer the
`https` address where your server leads there). Rules of smart playlists and what Navidrome
counted as played (the listening history, looking back, the start page, three modes, and the
look before a play is reported again) need Navidrome's own sign-in, which sends the password
itself: over `http` only after you agree.

Head tracking is off until you switch it on. The webcam then films while music plays on
headphones, and 10 seconds after. A test and setting the middle turn it on too, even with head
tracking off. Its pictures stay in memory and are neither kept nor sent.

Password and token are kept in the system's key store. Settings are in `~/.config/klang`. In
`~/.local/share/klang` are the listening log, plays not yet reported to Navidrome, the queue and
the lists begun before it, what was last exchanged of the queue with Navidrome
(`serverqueue.yaml`), the id of the output device the sound settings belong to (`eq-device.yaml`),
albums put aside for later, kept radio stations and their order, and downloaded Milkdrop presets
(about 180 MB), in `~/.cache/klang` downloaded music, covers, the names in your library (for the
search), the analyses of songs, Radio Browser's list, OPRA's list and, while an internet radio is
on, up to 1 GiB of what it sent (for winding back; gone as you leave the station).

## Data by others

- Headphone profiles: [OPRA](https://github.com/opra-project/OPRA), licensed
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/); each names who made it.
  Much of it comes from [AutoEq](https://github.com/jaakkopasanen/AutoEq). Not shipped with
  klang: loaded only with a yes, then limited to what klang's equalizer takes.
- Internet radios of the world: [Radio Browser](https://www.radio-browser.info), public domain,
  asked only with a yes in the settings.
- Town and region names, their places and German names: [GeoNames](https://www.geonames.org), licensed
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); cut down to what klang needs
  (`tools/radio-places.py`).
- Countries and states of the USA: [Natural Earth](https://www.naturalearthdata.com), public
  domain.
- The globe's coasts, borders, land and relief: Natural Earth, public domain
  (`tools/globe-map.py`).

## License

[EUPL-1.2](LICENSE). The licences of the code klang links come with the package, in
`/usr/share/licenses/klang/` (`klang-bin/` for that package).

## Development

How it is built: [ARCHITECTURE.md](ARCHITECTURE.md). What the player offers a mode:
[docs/PLAYER.md](docs/PLAYER.md). Releases: [RELEASE.md](RELEASE.md).

A mode is a QML page that talks only to `app` (`KlangApp`); where its files go is in
`ARCHITECTURE.md`, sketches are in `skizzen/`.

```sh
./start.sh demo                       # a made-up library, no server needed
cargo test
cargo clippy --all-targets
tools/structure-check.py
cargo run -p klang-cli -- check           # command line: check, play, describe, path, mix, devices
```

`cargo run -p klang-ui` builds no `klangd`: use `start.sh`. A binary started directly needs
Steam Audio's `libphonon.so` on `LD_LIBRARY_PATH`, as `tools/headless.sh` sets it.
