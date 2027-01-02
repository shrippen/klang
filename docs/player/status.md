# What plays, and who hears of it

**What plays, told to the server.** Where Navidrome lists the OpenSubsonic extension
`playbackReport` (asked once, `getOpenSubsonicExtensions`), klang reports the queue's song
with `reportPlayback` as "klang (<machine>)": another song, pause, resume, stop (also for a
mode, a station, the queue's end after 5 s and on closing), another tempo, and a place more
than 3 s from what the server works out (a seek, a stall). No heartbeat. A thread of its own
sends; only the latest goes. A failure (also of the question for the extension) is one line
in the log; the report goes again every 30 s, the place worked out anew, 5 times at most. Always `ignoreScrobble`: plays
are counted by klang's scrobble alone. The "now playing" scrobble is then left out. Other
servers get that scrobble as before. Code: `player/src/runner/report.rs`.

**Plays told later.** A play is written to `unsent.yaml` beside `history.yaml` (server, user,
song id, when it was heard, `sent`; 500 at most, the oldest drop out) until Navidrome took it,
and is sent with that time (`scrobble` with `time`). One at a time, oldest first, also after a
restart and across players opened anew (a closed player's waiting job sends nothing). No
answer or an error: again after 30 s, doubling to 30 min, at once when the server answers
something else or another song counts. A refused sign-in keeps the list and waits for such a
sign. Only code 70 ("no such song") drops a play. A list that cannot be written is not sent
from; the song just heard is then told once and not kept. An entry that cannot be read is
dropped alone, unknown fields are ignored, and an unknown `sent` counts as `maybe`.

A try that surely did nothing (it failed before a connection stood: name, TCP refused,
unreachable or too late, proxy, TLS; or HTTP 404; `klang_http::Arrival`) is simply sent
again. One that may have arrived
(`sent: maybe`) is first looked up in Navidrome's list (`/api/scrobble`, from 0.64; over http
only with the yes of `navidrome.plain-login-plays`):

- A missing entry proves something only if the list holds any play of this account (history
  may be switched off, which Navidrome does not tell); else it is dropped, never sent twice.
- Where there is no list but `ping` answers (before 0.64, `/api` answering 404, no yes): dropped.
- Where the list fails otherwise but `ping` answers (401, 403, 405, a page, a 5xx): the play
  steps aside, those never sent go on. It is looked up again after 30 s, doubling to 6 h,
  whatever else the server answers, and dropped after 16 failures (over a day and a half).
- Where `ping` fails too: the server is away, nothing is learnt.

History switched off after it had been on can still count such a play twice. Another account or
address leaves the plays of the first one waiting. Code: `player/src/core/outbox.rs`,
`runner/outbox.rs`, `library/unsent.rs`.

**Next on the beat** (smart mix only; `player/src/core/beat.rs`, `smartmix/src/onbeat.rs`).
`skip()` never cuts. Out of a song of the queue it lets it play to its next bar line, at least
0.5 s ahead (so at most about a bar and a quarter more), where the next song enters on its first
bar and takes over in 2 bars. `status.skipWaits` is true until then; queue, `status.song`,
history and scrobble change when the next song begins, as at any transition, and `next.mix`
shows it. Needed for that: the bars of the whole song playing (the grid of `loadGrid`) and of the
next one's start, asked ahead, with tempos within the smart mix's limits.

Where the bar is known but no such mix fits (tempos too far apart, the next song's start without
bars or not analysed yet, too short for its way back), both keep tempo and pitch and blend over
in 1 s, equal power, on that bar line; the next song's first beat lies on it, or its start where
that is not known.

A blend lasts no longer than the song going out has left (0.1 s at least). Should that song end
earlier than said, the one coming in reaches its level within 0.1 s.

Where only the beats of the song playing are sure, not which is a bar's first, the same 1 s
blend begins on its next beat (`smartmix::next_beat`), also where the count slipped at that place of the song (`unsure` of `loadGrid`). A transition at the song's end does not
use beats.

**Next during a transition** (smart mix or crossfade) that began by itself: nothing further is
skipped. The old song goes within about 1 s, along its curves, the new one is at its level
within about a third of a second (both together stay about as loud as one) and stays the song
playing; its way back to its tempo goes on as before. It is logged as heard at once. The next
`skip()` goes on. No beat is waited for: the new song already runs. A transition a skip asked
for (the blend, the mix on the bar) is not shortened: there `skip()` goes on as below, so
pressing again and again pages through; a second press takes the old song out in 0.1 s. Not
shortened either, `skip()` goes to the song after the new one: out of a pause in the transition
or without an open output (a cut), while another song asked for is still on its way (to the one
after that), and where a repeated song mixes into itself (to the next). `back()` is unchanged.
A stop, a jump or `back()` within that second cuts the new song, not the rest of the old one:
it fades out as begun.

A skip never waits for an analysis: without bars or beats of the song playing it blends over in
1 s at once. So it does with repeat one, the sleep timer's "end of song", while a mix it asked
for runs, near the end of a song, and while the next song is still being chosen or fetched (once it is there, if the
old one still plays). A second `skip()` while it waits does too. Pressed again and again, one song
goes out and one comes in (the louder of a blend under way goes out, the other is gone in 0.1 s).
It cuts as with other `mix.mode`s out of a pause, under a mode or station and without an open
output.

A pause (the timer's too), a seek, going to the start, a jump or other music call the mix off:
the next song then comes as it would have. A queue edit that puts another song next skips to
that one at once.

The song playing keeps its tempo (ratio 1). The next one comes in at it, its bars on the
other's, and after the mix glides back to its own, at most 0.4 % per bar (6 % take 16 bars).
`mixing` ends with the mix. A second skip during the glide brings the song after in at the
tempo heard; a seek ends the glide. No mix on the beat either where the next song is too short
(30 s must be left after the glide).
Smart mix off, stop and the sleep timer's "end of song" end the wait (the song then runs out);
the DJ off or of another mode takes a waiting guest out and skips to what comes instead.
A mix planned for the song's end (by klang or the server) that would begin before the glide is
over gives way to the plain crossfade. A mode that takes the song over lets it glide on.

**A semitone where the keys clash** (#359; klang's own plans only, both of smart mix and of a
skip on the beat; no setting). Where both keys are known and do not mix on the Camelot wheel,
the next song comes in one semitone up, else one down, if it then mixes; its tempo is not
affected. A skip goes by the key that sounds where the mix falls, a moved song's moved one.
After the mix it glides back to its own pitch over 20 s. No shift on a song too short to be
back 30 s before its end, on a gapless change, a crossfade or AudioMuse-AI's plan.

## Know what plays

| Property | Content |
|---|---|
| `status` (JSON) | `{song, scene, ambience, rests, station, guests, next: {song, made, mix}, mixed, position, ahead, length, paused, sleep, tempo, repeat, undo, mixing, skipWaits, layout, binaural, voices: [{id, level, heard}], haptik, head, onAir, devices}`. `head` as below, "The head". `onAir` null, or the internet radio on: `{id, name, cover, homePage, state, title, song, why, station, placeId, held, behind, marks}` (`docs/player/radio.md`, "Internet radio"; `station` and `placeId` only for a station of the list, else null). `airWaits`, shaped like it, is the station waiting under a mode, else null; `eqFor` (`{id, name}` or null) the device the equalizer is for; `notExclusive` (`docs/player/sound.md`) why the output is shared though it was asked for alone, else null. `guests` true while the queue is one the DJ brings guests to; `song` null when idle; `scene` true while a mode's scene or ambience is on; `ambience` the mode whose ambience sounds, else null; `rests` true under a mode whose end brings no music back (the queue was paused or silent before it, or there is none); `station` the id of the station tuned to, else null; `next` null until the next song is chosen; `next.mix` (null until it waits in the engine) and `mixed` (how the song playing came in, if by a transition and not sought since; else null) are `{from: {id, title}, to: {id, title}, path: [[t, a, b]]}`: `t` seconds after the mix begins, `a` is the second of `from` and `b` of `to` that is heard; between points both run evenly, before the first and after the last at their own speed (1). After a skip on the beat the points go on after the mix while `to` glides back to its tempo, `a` standing still. `from` ends at the last `a`; `to` begins at the first `b`. In `mixed` they are where the mix really began: sought past its planned start, or with the next song chosen only after it, it begins where the song then is, and the path says so (cut where `from` runs out); `haptik` null without Intiface; `length` null when unknown; `binaural` false where the device cannot hear points binaurally (above 48 kHz; headphones are then heard as speakers); a voice's `level` is the gain it glides to, `heard` how loud it sounds now (after strip, curve and place fall-off; a peak, about 0.25 for a full-scale tone at level 1, released over ~0.3 s; 0 while it is silent); `mixing` 0..1 during a mix, else null. `undo` is `{kind, count, named}` (as an entry of `begun`) for what `undo()` would bring back, else null. `{}` until the player is open (`ready`). `made.by`: gapless, crossfade (`why`), server (`style`: AudioMuse-AI's `beat_mix`, `beat_rise`, `percussion_mix`, `eq_blend`, `filter_rise`, `vocal_handoff`, `crossfade`, or `other` for a name not known; `tempoFrom`, `tempoTo`: beats per minute it measured, each null if it sent none), here (`semitones`: 1 or -1, only where the next song is moved). |
| `queue` (JSON) | `{playing: key or null, waits: seconds or null, entries: [{key, broken, next, guest, song}]}` in playing order; `next` is the mark of `docs/player/queue.md`, `guest` see `docs/player/queue.md`, "The DJ"; before `playing` what was played. An entry keeps its `key` while the queue lives (a song may stand twice). `playing` moves at once on a jump, `status.song` when the song is heard. |
| `position` in `status` | The second of the song heard now: what is rendered less the stretcher, the limiter and sound chain, the output ring and the device's latency (3 s at most for the position; unknown counts as none). Held at the song's start or the seek's target until that is heard, and never goes back but by a seek or another song; `song` changes up to that lead early, with `position` at the start. MPRIS tells the same, and `Seeked` again once a place that stood runs; the server report too. The transitions are planned past what is rendered, and an undo goes on from there. A followed song that ends by itself counts as heard to where it was rendered (a file cut short not to its promised length), one mixed out to where the mix began; a mode's part counts from its start. |
| `ahead` in `status` | Seconds of the song rendered past `position`: what a mode begins now (`fadeTo`) is heard after them. |
| `level`, `low`, `mid`, `high` | Loudness 0..~1 as it reaches the ear (device latency compensated). |
| `beats` | +1 on every beat heard. |
| `spectrum` (JSON) | 32 values 0..1, 30 Hz–16 kHz, log-spaced; 0 is -70 dB or less, 1 full scale. |
| `samples` (JSON) | `{rate, samples: [l, r, …]}`: the last 2048 stereo frames of the mix, as measured for `level`: before EQ, width, limiter and volume, ±32767 full scale; empty unless a display called `watchSamples()` (each call needs its `unwatchSamples()`; the last one ends the sending). |
| `begun` (JSON) | Up to five queues put on with `playFrom` (or taken up) and left before their end for another queue, or whose rest a mode replaced (`queueList`), newest first: `[{id, kind, count, named, song, position}]`. `kind`: `album` (`named`: a song of it), `radio` (`named`: the song it began after), `songs` (`count`). `song` is the one it waits at, `position` its second. One more entry may be the queue another device saved on the server (see `docs/player/queue.md`, "The queue on the server"), with `from` (the device, or the program's name) and `changed` (Unix seconds it was saved). Not there: what the person left within 30 s of its first song, what was played to its end here, and an older place of the same songs. |
| `trouble` | Last problem in words for the person, also a Navidrome that does not answer or is not set up (every mode shows it). Cleared by `start()`, `reconnect()`, by a `setSetting` that worked and when the person closes the message, not when music plays again. |
| `ready`, `muse`, `connection` | Player open and Navidrome answered; AudioMuse there (only when `ready`); per-server state: `{state, problem, detail}`, Navidrome's `ok` over http with `readable` (the address asked) and `https` (the address it leads to, else null); and `serverWays` (Navidrome finds ways itself; told a moment after the checks). |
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

### The head

Setting `head`: `{follow (default false), source ("webcam"), camera (a name, or null for the
first), middles}`. On headphones (`dsp.hearing`), in stereo at 44.1 or 48 kHz, the flat mix
then comes from two speakers at ±30° that stand still while the head turns, points keep their
place, and crossfeed is off. On speakers the window shows headtracking off and inactive, marks
nothing and switches no camera on. The camera is on only while music plays and 10 s after, or while a
test or calibrating is on; its pictures stay in memory for the moment they are looked at.
Without an output, or while a stream has nothing to play, no music plays. A `source` klang does
not know reads as `follow` false.

Where it is changed: the settings card "Headphones" (`HeadphoneCard.qml`, `HeadSection.qml`,
words in `headtracking.js`), the headphones button in "Jetzt", over a mode and in the
miniplayer (`HeadphoneButton.qml`, its panel `HeadphonePanel.qml`), and the palette
("Headtracking on or off", "Front is here", "Set up headphones").

`headWish(wish)`: `front` (below); `test` switches the camera on, also in silence and with `follow` false (on
headphones the music follows meanwhile); `calibrate` finds the middle: 3 s countdown from the
camera's first look, then the mean of 1 s of looks, taken only if a face was in most of them
and held still (within 5°); `reset` forgets the camera's middle; `done` ends test and
calibrating. On speakers both end at once and no camera runs. A test also ends after 2 minutes without music, after 10 minutes where the head
turns nothing one hears (`follow` false, surround or the rate), and with its window. The window
ends both when the section leaves the screen or nobody sees the window (`WindowSeen.qml`:
under Wayland a minimized window is only unexposed).

The middle is kept per camera name in `head.middles`: `{<name>: {front: [w, x, y, z], yaw,
pitch}}`, `front` the head looking there in the camera's frame, `yaw` and `pitch` where the
camera stands from it (degrees to the right, up). A camera without one takes the first calm
look. It belongs to the camera at work: with none chosen, another one that the tracker takes
by itself gets its own. Two cameras of the same name share one middle. A middle klang cannot read is left aside alone (`docs/player/settings.md`). However a camera stands, turning the head about the upright it had then reads as pure yaw.

Without a kept middle the front is the first way the head looks calmly for 0.7 s.
`headWish("front")` ("Front is here") makes the next look with a face the camera's middle and keeps
it as calibrating does; without a face for 5 s it is given up (`calibration.step` `unseen`),
and it keeps no camera on. "Front is here" leaves a countdown alone (the button is
inactive meanwhile). Calibrating goes on to its own end where a test ends. That it
did or could not is told for 10 s; a camera that failed is named (`calibration.trouble`,
`detail`) until something new is asked or the section is left. A head out of sight is held for 0.5 s, then the music
goes to the front over 1.5 s. A head lost more than 30° aside of the camera is held for 5 s:
there the camera loses a face that is still there.
The music never jumps (but to "Front is here"): it turns 400° a second at most, and 60° to a
head found again far from what is heard after 0.6 s or more. A measure is doubted when it lies
further off the course of the two before it than a head can get (speeding up by 6500° a second
each second, at least 6°), for 1.8 s or until three looks of a sure model are on a smooth course
again, and while the points model is not sure of the face (below 0.97): then the music follows
sluggishly, at 60° a second at most, without looking ahead. The
model reads a turned head as turned less than it is, and is unsure from about 50° (tried on a
rendered head; a face there is also sought in a tighter piece). A look counts from when its
picture was taken (the driver's stamps), not from when it was worked out; the look ahead counts
that age and stops at 3°. The limits are set by a recording of a real head
(`crates/head/fixtures/aufnahme.yaml`, its owner's consent; tests `follow/recorded.rs`).
`status.head` is `{state, yaw, trouble, detail, cameras, camera, middle: {yaw, pitch} | null,
test, heard, calibration: {step, left} | null}` (`step`: `countdown`, `hold`, `done`, `moved`,
`unseen`, `failed`; `heard`: the head turns the music): `state` `off`, `unheard` (speakers,
surround or the rate), `rests` (no music: camera off), `opens`, `seen` (`yaw` in degrees to the
right), `lost`, `failed` (`trouble`: `no-camera`, `gone` (the chosen one; no other stands in), `busy`, `denied`, `unfit`, `failed`; tried
again every 3 s). While the camera is on, the symbol in the panel says so too, and so does the
headphones button. A page that draws the head asks `headWish("watch")`: `headYaw` (degrees to the
right, as the music gets it) then follows about thirty times a second, until `headWish("unwatch")`. Try it without
klang: `cargo run --release -p klang-head --example head`; with `--record FILE` it leads
through a minute of moves and writes every look as numbers (YAML, never a picture), which
`KLANG_HEAD_RECORD=FILE cargo test -p klang-head replay_a_recording -- --nocapture` plays
through the filter again. Tests: `tst_headtracking.qml`, `tst_headphones.qml`,
`tst_bar.qml`, `tst_mini.qml`, `crates/player/src/runner/heed/tests.rs`,
`crates/engine/src/behaviour/head.rs`.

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
