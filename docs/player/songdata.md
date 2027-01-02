# Data of a song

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

| Call | Result (property, then the report `loaded`) |
|---|---|
| (a song) | Every song in the views is `{id, title, artist, album, albumId, year, genre, genres, artists, albumArtists, contributors, duration, track, disc, bpm, plays, starred, rating, cover, file, loudness}`. `file` is `{format, bitrate, rate, depth, channels}` (suffix; kbit/s, Hz, bits; null where the server does not say, OpenSubsonic only), `loudness` `{trackGain, trackPeak, albumGain, albumPeak}` (dB; peaks linear; null without ReplayGain tags). `Booklet` shows them as the sound path: file and loudness for every song, plus, for the song playing, what klang does and the output (with `status.output`: shared or exclusive, the device's rate, and against the file's rate "converted from …" where they differ, "as the file" where a card had alone runs at it). The upmix is shown when the status `layout` is not stereo (the engine upmixes by the output layout, not by `dsp.upmix.layout`); the level is the ReplayGain value that applies (the other one if the chosen one is missing); the order is the chain's. Headphone hearing is not listed: it acts only on placed sources, and a song is flat. Volume and device are the settings and say so (a sleep fade or a not yet connected device may differ). The tempo and the device's real name are not reachable from QML, so they are not shown. `artists` and `albumArtists` are `[{id, name}]`, `contributors` `[{role, subRole, id, name}]` (`subRole` the instrument, or null), `genres` names; all empty from a server without OpenSubsonic. A person's `id` is the one for `loadArtist`. A classical song also has `works` (names) and `movements` (`[{name, number, count}]`, `number` and `count` null if not told); other songs have neither key. |
| `loadLyrics(id)` | `lyrics`: the words of a song, `{id, lines: [{at, text, words, also}]}`. `at` is the second a line is sung at, null in all lines of a text without times; an empty `text` is a gap between verses, or nobody singing. `words` `[{text, at, end}]` are the line's words or syllables, joined they are `text` (untimed text goes with the word before), `end` may be null; empty where the server times only lines (no OpenSubsonic songLyrics version 2, or its offsets are broken). `also` is `{translations: [{lang, text}], pronunciation}` (ISO 639 `lang`, `und`/`xxx` not known; transcription or null). Of several voices only the main one is there. Of several texts the first timed one; `empty` if the server has none. Match `id`: the song may have changed. In QML `LyricsView` (`app`, `songId`, `position`, `playable`) does all this: the words of the line sung light up as they are sung, transcription and translation (the system language's first) stand under their line, each switched off by its chip (kept as `uiPronunciation`, `uiTranslation` by the window). |
| `loadWave(id)` | `wave`: the loudness of a song over its length, `{id, points: [0..1]}`, 300 RMS values scaled so the loudest is 1. Needs the whole file: it joins a download that runs (never a second one) and then decodes it, so it can take as long as the download; kept in the cache folder `waves-1/` (YAML, two digits; the number is the analysis' version; folders of earlier ones are removed, a higher one stays) and answered from there next time. `failed` if the file does not decode. Match `id`. In QML `Waveform` (`app`, `songId`, `position`, `length`, `playable`) draws it over the seek slider of `NowTab`, not asking again for a song whose wave is there; a click or drag goes there. Its room is always there: without data a flat line stands in it (Accessible says it loads or there is none), the bars grow out of it, and on a new song the old ones sink first. |
| `loadWaveFine(id)` | `waveFine`: `{id, rate, low, mid, high}`, the loudness of a song in three bands (below 200 Hz, 200 to 2500 Hz, above), `rate` (50) values a second; each band a string, one character a value: its place in the base64 alphabet, 0 to 63, is the square root of the loudness, the loudest of all three bands 1. Needs the whole file, as `loadWave` does, and is made from the same decoding. Kept in the cache folder `bands-1/` (YAML; strings, not lists, to stay under 200 KB for the longest file), only once this was asked for; over 100 MB the oldest go. `loadWave` alone keeps nothing there, its bands stay in memory for the last few songs. `empty` with empty strings for a file over 20 minutes; `failed` if it does not decode. Unlike `loadWave` several may be on their way (`replaced` only while waiting for the player). Match `id`. |
| `loadGrid(id)` | `grid`: the bars of a song, `{id, bpm, bars: [seconds], loudness: [0..1], unsure: [index]}`: where each bar begins and how loud it is, the loudest 1. klang computes it over the whole song with the analysis of the transitions (4/4 only; beat one counts as sure only where nearly all stretches of four bars put it before the second best. Where a run of bars counts otherwise, the lines in it and one bar around are named in `unsure`: beats, no bar starts to go by. Where the count does not come back, that is from there to the end; with more than three in ten bars like that, beat one is unsure for the song. The ends the transitions are planned from are cut before the first such bar, seen from the song's edge, and unsure with fewer than eight bars left; a song below about 70 BPM counts double, a beat it loses shifts every bar after it). Needs the whole file, as `loadWave` does; grid or verdict are kept in the cache folder `grids-6/` (YAML; the number as for `waves-1/`, and `beats-5/` for the ends the transitions are planned from). `empty` with no bars when there is none worth trusting (no beat, unsure, also where only which beat is a bar's first is unsure (those beats are kept for `skip`), free tempo, a file over 20 minutes); `failed` if the file does not decode. Match `id`. |

## Signal path

While something is heard and decoded, `status.path` is `{origin: "song" | "radio" | "mode",
file: {codec, samples: "int" | "float" | "lossy" | "unknown", bits, channels, rate},
transfer: {format: "original" | "opus" | "mp3", kbps}, volume, levelDb, curveMakeupDb,
changes: [name]}`,
else null. `file` is what arrived and was decoded, `transfer` what the server was asked for.
`changes` empty: the file's values reach the output (lossy: the decoder's). Decided in
`crates/player/src/path.rs` from what the engine reports (`Status::signal`), the settings and
the output. Names: `transcoded` (asked converted, or another codec, rate, depth or channels
than listed), `unknown`, `mode`, `channels` (mono, or folded to stereo), `precision` (above 24
bit integer or 32 bit float), `resampled`, `interpolated` (after a change of output rate, or a
mix that found no free stretcher), `tempo` (the tempo control, or a transition that changes a
song's tempo), `pitch` (the song moved a semitone for a mix, or on its way back; both
where its tempo changes too), `mixing`, `replaygain`, `fading`, `preamp`, `headphone-curve`, `equalizer` (with
bands), `width`, `crossfeed`, `room` (heard from two speakers in the room while
the head is followed; no `crossfeed` then), `compressor`, `magic` (Klangzauber), `upmix`,
`limiter` (it turned peaks of this song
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
`years:1990:1999`). The button is a toggle, marked while the booklet is in sight: pressed again
it leads back like "Back", also after the song changed or while a station is on; from a page
opened out of the booklet, or from another tab, it returns to it, turned to the song on. There is never a second
booklet in a tab. Narrow, there is no booklet. Test: `tst_booklet.qml`.
