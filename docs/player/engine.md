# Engine

## The engine's scene

Underneath, the engine plays one **scene** (`klang_engine::Scene`, `Engine::set`): a list
of sources, each a track with an id of its own, a level, a start point, once or looping,
when it begins (now, at a point of another source, some seconds before another's end,
right after it), the curves of mix plans it follows (one leading in, one leading out), its
own **strip** (three EQ bands, high- and low-pass) and its **place**: flat (its own
stereo) or at a point around the listener (metres; the listener faces +y, +x is right),
heard there by distance (falls off beyond 1 m; moves glide) and, as the sound setting
**Listen on** says, by pan between the speakers or binaurally on headphones (an ambisonic
bus of second order, decoded by Steam Audio: also behind and above; only at 44.1 and
48 kHz, above that on speakers). Set a new scene and the engine
gets there: sources it already plays keep playing, new ones begin, the rest glide out.
The player's core (`crates/player/src/core.rs`) turns plays, mixes and scenes into
scenes; each song it places gets a source id of its own (`<song>#<n>`), so a song can
follow itself. Up to 255 sources; one the listener cannot hear (below -60 dB, curves
included) gives up its decoder and only keeps its time, and takes one again when raised.
A few decode threads (`decoders.rs`) feed all decks; a loop's rounds join without a seam.
A track may be a file still being written (`Track::growing`): it starts once the first
bytes are there, waits (silent) when decoding catches up with the download, and seeks only
once the file is complete: a start point above 0 (also a smart mix's entry) waits for all of
it. Catching up (a source heard again) is the exception: such a file is read from its start
and skipped through, and sought to its time once it is whole and that is still far off.

**A plan's tempo keeps the pitch.** While a curve of a mix plan plays a song faster or
slower, the song goes through the tempo's stretcher (`engine/src/stage/bend.rs`): the deck is
read as it is, ahead by what the stretcher holds, and the curve is given to it that much
early, so beats, `position`, events and `AfterEnd`/`BeforeEnd` count what is heard. A song
that goes into it or out of it while heard fades over 20 ms, at most 5 ms times the tempo off
its beat; the incoming song starts on its entry. A plan at normal tempo leaves the music bit
for bit. Four stretchers are made with the stage (an outgoing and an incoming song, and a mix
still fading); with none free, or a deck too empty to fill one, the song is read faster or
slower, pitch and all, until there is one. A seek leaves the stretcher; at a change of output
rate a new one goes on with what was not heard yet, converted: no gap, the pitch stays. The
up to 5 ms the joins leave between `position` and the deck are given up at 1 ms a second, so
the position never jumps.

**A semitone apart from the tempo.** A plan can move the incoming song's pitch
(`Plan::pitch`, `Source::pitch_back`): it comes in moved, and after the mix finds its own
pitch again over 20 s, through the same stretcher and past it after that. Above 8 kHz it moves
by as many Hz as there, so cymbals and hisses stay closer to what they were. A seek gives it its
own pitch at once. Where no stretcher is free it sounds as it is until one is.

AAC-LC is decoded by symphonia. HE-AAC (v1, v2) and more than two channels need the
system's `libfdk-aac.so.2` (`engine/src/fdk.rs`, loaded if there); AAC at a core rate of
24 kHz or less goes to it too, as HE-AAC in ADTS or in an M4A whose header begins with
AAC-LC (SBR implicit or appended) may not show before. Without the library such music plays
its core only (half the rate, HE-AAC v2 in mono), and a file whose header begins with SBR
(M4A) fails with a reason that names the library. Tests that need it print `SKIPPED`
without it.
A library without SBR decoder (Fedora's `fdk-aac-free`; `aacDecoder_GetLibInfo` lists no
`FDK_SBRDEC`) plays such music at half the rate, without highs, HE-AAC v2 in mono. The first
such track then gives one `trouble` while `klangd` runs, also over reconnects, in the window
in German or English; so does music that plays its core only for want of any library. Such a
track is ADTS with a core of 24 kHz or less, or an M4A or MKA whose header names SBR (at its
start or appended) or a lower rate than the file does. One that names AAC-LC and the file's
own rate gives no notice, though SBR may be implicit: slow AAC-LC audiobooks are common,
such HE-AAC is rare, and a false notice would use up the only one. ADTS that slow does give
it, plain AAC-LC or not.

A track may instead be a **stream** (`Track::stream`, `klang_engine::Stream`), a source
without end that someone fills: `connect(content type)` per connection, `push(bytes)`,
`ended()`, `failed(why)`; `unread()` says what no deck has read, and `keep_order()`, for a
filler that reads from a store and may be connections ahead, makes a deck begin with the
oldest connection not given up, not with the newest. A connection is complete once the next
is told, also with no byte yet (`connect("")`); one that does not open is given up. It keeps the newest 1 MiB in memory (a full buffer drops the oldest
and never holds up the filler). It opens with 32 KiB (4 s at 64 kbit/s, 0.8 s at 320); it
goes silent only once all it had is played, and on again with 3 s of audio (at least 32 KiB,
at most 256 KiB), so that a station too slow pauses seldom; meanwhile `status.waiting` is
true. It has no length, plays once, ignores seek and
start point; the position counts seconds heard. A new connection, also of another format, and
each title of a chained Ogg go on in the same source. Behind dropped bytes MP3 and AAC go
on at the next frame, Ogg at the next page. After 512 KiB without audio (an Ogg title whose
header was dropped, junk) MP3 and AAC are opened anew at what is there; where that does not
help the source fails with `klang_engine::STREAM_LOST`, and a new `Stream` on a new
connection does. One deck reads a stream: the newest; an older one ends with what it has
decoded. A heard Ogg stream under a new source id therefore fails at once with `STREAM_LOST`
(its header is past); MP3 and AAC play on. A stream decodes on a thread of its own, not in the decode pool: it may wait for
bytes that never come. Following the song's rate
(`Rates::Follow`), the card takes the rate of the first connection, however long that takes.
A paused stream goes on filling: who wants what is sent after a pause makes a new one.
The player's stations come this way, received by `klang-live` (not HLS, not
old Shoutcast servers that answer `ICY 200 OK`).

## The engine's output

`Config::sharing`, `Config::rates` and `Engine::set_output(device, sharing, rates, layout)`
take `Sharing::Shared` (`f32` at the device's rate; through the sound server where the id is
one of its devices, such as `default` or `pipewire`, while a card's own id is opened as it
is) or `Sharing::Exclusive`, and `Rates::Fixed` or `Rates::Follow`. The player asks for `Exclusive`
for the chosen device while `output.sharing` says so, never for the default one, also not
after a loss, and passes `output.rates` on.

**The song's rate** (`Follow`, exclusive only). Between two songs the card takes the next
file's rate, if it offers it exactly: only from silence, never mid-song. Not while anything
else sounds (a crossfade or smart mix, voices, a scene of several parts) nor for a loop; then
the song is converted. A song that follows one of another rate, or comes from silence, waits
while the card plays out and opens anew (about 0.1 s closed); after a fade of up to 0.5 s it
also waits for the old one to be gone (about three times the fade); over a longer fade it is
converted to its end. A rate unknown after 2 s, or a card that does not open at it, means
converting; such a rate is not tried again until the output is asked for anew. Events then
come as `Ended` of the old song, then `Started` of the new one.

**What that means for the player and the modes.** In the gap the engine's `status.playing` is
none. The player already names the coming song: as soon as the one before ends, and for a
song put over another, `status.song`, the queue, `position` (its start) and `length` (from the
library) are its; skip, stop and seek act on it. A queue that goes on from silence into a song
names it at once too, with the second it goes on at (`waits` is null from then on); a song
from its start comes with `Started`, a moment later than shared. Nothing is lined up
behind a song while another is on its way to take its place. A mode's scene never changes the
rate, but the song it
gives way to may begin after a gap: take `status` as it is and do not time anything by the
end of the song before.

`Exclusive` needs a card in the id (`front`, `sysdefault`, `hw`, `plughw`, `surround…`, with
`CARD=`; not `default`, `pipewire`, HDMI or S/PDIF). The engine opens `alsa:front:CARD=…,DEV=…`,
unconverted, in the best of `f32`, `i32`, `i24`, `i16` (TPDF dither for `i16`), at 48 kHz or
the offered rate nearest to it (following, the songs' from then on). Channels it lacks fall back to stereo, else to the fewest a
layout fills (3, 4, 6, 8); a card with none of these is refused. Before that it reserves the card
(`org.freedesktop.ReserveDevice1.Audio<n>` on the session bus, priority 10), so WirePlumber
lets go; without a session bus it opens unreserved, and one that ends takes nothing away. One who asks with a higher priority gets
it: the engine closes the card and reports `DeviceLost` with `Loss::TakenBack` (a vanished
device: `Loss::Gone`); the player then goes to the default device at once.

The buffer of a card open alone holds 48 ms (two periods, within what the card offers).

The sound server says yes a moment before it has closed the card, so a busy one is tried again
for up to 1 s. From one exclusive output to the next on the same card the reservation stays.
Given back, the card is left alone for 0.7 s: the server looks at it, and finds it broken if
someone opens it meanwhile. A card another program has open without reserving it (`aplay -D
hw:`) stays reserved until it is free, another asks with a higher priority, or klang ends:
given back while busy, the server would drop its output for every program. Changing from exclusive to shared so takes about 0.9 s of silence.

An output that does not open leaves the one before playing, if that is another device, or
was shared and was another wish: never a card alone that is asked for shared. Else a card
asked for alone is tried shared (as at the start), and last the default device (`held`
`Fallback`). `Event::OutputFailed` says why the first try failed, in words and as `denied:
Option<Denied>`; only with no default either is it `DeviceLost`.

At the start, where nothing opens, the engine runs without an output and reports
`DeviceLost`, so the same rules hold.

A lost device is asked for again; lost once more in a row, the default one is, and after
that none. In a row: no output opened since the last loss, or one that held less than 2 s
(`Status::openings` of the engine counts them, a change of rate between songs not among
them).
After `TakenBack` the card is
not asked for again until the person does (`reopen`, another device or sharing), not by a
change of layout either.

What is open: `status().output`,
`Opened { id, held, sharing, rate, format }`; the player keeps the reason as
`Status::not_alone`. `OutputDevice::alone` says whether a card can be asked for.
