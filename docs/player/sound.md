# Sound and outputs

| Call on `app` | What is heard |
|---|---|
| `findHeadphones(text)` | `headphones`: `{text, hits: [{id, vendor, model, profiles: [{author, details, preamp, bands, cut, unknown}]}]}`, the headphones of OPRA (below, "Headphone profiles") whose name fits `text`, best first, at most 30; 100 characters of `text` are read. An empty `text` only loads the list (`empty`). `bands` as `dsp.eq.bands`; `cut`: bands beyond the 10 there is room for; `unknown`: kinds left out. Returns a load id (kind `findHeadphones`, only the last one asked fills it). Without the setting `opra` it is `failed` with `no-consent` (no `trouble`), and nothing goes out. Needs no Navidrome answer beyond the open player. |
| `reopenOutput()` | Opens the chosen output anew: after it was gone the music plays on the default one and does not go back by itself. The settings call it from "Back to <name>" and when the same device is chosen again. `status.output` is `{id, held: "asked" \| "fallback", sharing: "shared" \| "exclusive", rate, format: "f32" \| "i32" \| "i24" \| "i16"}` or null (no output open, or it was lost): the device played into, whether it stands in for the chosen one (`KLANG_DEVICE` counts as the choice), whether klang has it alone, its rate in Hz and the samples it takes. `status.notExclusive` is `"busy"` (another program plays on it), `"reserved"` (another keeps it), `"no-card"` (no card of its own), `"taken"` (another program asked for it and got it: klang plays on the default device and does not take it back by itself), `"failed"` or null: why the chosen device is not open alone though `output.sharing` asks for it. It stays until it is open alone, or another device, layout or sharing is chosen. |
| `setSound(device, changes)` | Changes to the equalizer, headphone curve or preamp of the output `device` (`""`: none): `changes` is JSON `{key: value}` of `dsp.eq.enabled`, `dsp.eq.bands`, `dsp.preamp-db`, `dsp.headphone-curve` (whole or value by value), taken whole, or not at all where another device is there (below, "Equalizer per output device"). |

| Call | Result (property, then the report `loaded`) |
|---|---|
| `loadOutputs()` | `outputs`: this computer's sound cards, `[{id, name, isDefault, channels, exclusive}]` as the engine lists them (ids as `output.device` takes them; `exclusive`: the id names a card whose `front:` device is listed too, so it can be had alone — nothing is opened or reserved to tell); kind `outputs`, only the last one asked fills it. It needs no server and no player, so it also works when the chosen device does not open. Listing probes every card and can be slow; a card another program holds alone may be missing. |
| `eqCurve(eqJson, hzJson)` | Answers at once, in the window: the gain in dB of the EQ `eqJson` (as the setting `dsp.eq`) at each frequency of `hzJson`, from the filters' own coefficients at 48 kHz; `"[]"` if either is not that. |

**Klangzauber** (`klang_dsp::magic`, in the chain after the compressor, before upmix and
limiter): four fixed sounds over all klang plays. Settings `dsp.magic.variant` (`"room"`,
`"hall"`, `"old-record"`, `"dream"`, or null: off) and one amount 0 to 1 per variant
(`dsp.magic.room`, `.hall`, `.old-record`, `.dream`; default 0.5), whatever the output
device. Off or at 0 no bit changes. The loudness stays about the same (a follower, settling
within seconds; it holds in silence, follows much quieter music after 3 s and another
variant at once), no latency. Pause, stop and a song's end: the tail rings out (below -80 dB
the engine rests again); a seek or another song only cuts what goes in; a card following
rates fades a tail out in 0.3 s and changes, so no song waits longer for it. A change of the
output's rate or layout cuts it. The popup
`MagicPopup.qml` (words in `magic.js`): a card per variant, what the chosen one does, "Off",
one slider, the way to the equalizer. Opened by the button beside the song (`HeadKeys.qml`,
marked while on), the equalizer card of the settings (`MagicRow.qml`) and the palette (at that
button, or at the player's card where it is not in sight); Escape or a press beside closes it.
Tests: `engine/src/behaviour/magic.rs`, `dsp/src/magic/tests.rs`,
`tst_magic.qml`.

**Equalizer and headphone curve** are two stages of the chain, each with its own preamp (the
gains add; the limiter holds the sum). `dsp.eq` with `dsp.preamp-db` is the person's taste,
heard on speakers and headphones. `dsp.headphone-curve` (`{name, preamp-db, enabled, bands}`)
corrects the headphones and is heard only with `dsp.hearing: headphones`, also on the
binaural way. On average it sounds as loud as none (`dsp/src/makeup.rs`): a fixed makeup
from the curve's response, K-weighted over a spectrum close to the mean of recordings, is added
to its preamp, 10 dB at most; a single song may differ by a dB or two. Without the limiter
only as far as preamps, curve and equalizer stay at or under 0 dB; the card says it may then
sound quieter. The signal path names preamp and makeup. Crossfeed too is heard only
there. Off, neither changes a bit. A `settings.yaml` of a build between 0.1 and 0.2,
where a profile was written into the equalizer (`eq-profile`, `profile` of a device), is read
as the curve, the equalizer then neutral (`settings/old.rs`). The signal path shows the curve
as a station of its own (change `headphone-curve`).

**Equalizer per output device** (setting `eq-per-device`, default true; `core/device.rs`):
`dsp.eq`, `dsp.headphone-curve` and `dsp.preamp-db` are what is heard, `eq_device` says which device that belongs to,
`device-eqs` keeps them for each device: `{<key>: {preamp-db, eq, headphone-curve}}`, never removed. Another
device open (chosen, unplugged, plugged in again) brings its own; one never heard takes what is
there. A change is kept under `eq_device` by the save that writes it; one made without a player
stays with that device. While it is not known what is open, `eq_device` is absent and `eq_left`
names the last one: a change then is kept where that one returns and dropped where another does.
With the setting off both are absent. Both are state, not settings: kept as `device` and `last`
in `eq-device.yaml` beside `history.yaml` (`keep.rs`). A save with a new owner writes it into
`settings.yaml` too (`eq-device`, `eq-left`, one step with the sound), then the file, then takes
it out again; what stands in `settings.yaml` counts first (`settings/file.rs`). Off: one sound for all, what was kept stays. The key is
the open device's cpal id (`status.output.id`, e.g. `alsa:front:CARD=…,DEV=0`: by the card's
name, so the same after a restart or replug; two cards of one name may swap). Behind
`alsa:default`, `alsa:pipewire` and `alsa:pulse` the sound server is asked with `pactl`
(`engine/src/output/sinks.rs`): `sink:<name>` or `sink:<name>:<active port>`, so speakers and a
headphone jack differ; `pactl subscribe` tells of changes, gathered for 300 ms. It runs only
while such a device is open and the setting is on. A question that fails or takes over 3 s
leaves the device unknown and is asked again after 1 s, 2 s … 30 s; so is a `subscribe` that
does not start. Without `pactl`, or with none of the first three answered, the device goes by
its own id (asking goes on if `pactl` is there). A card chosen by itself and the same card
behind the server are two entries. The window has `status.eqFor` (`{id, name}` or null) for the
line under the switch (`EqDeviceRow.qml`, `tst_eq_device.qml`), which also says when the device
is not known, or was never. A profile chosen for a device no longer there is said to be dropped.
Where `eq_device` changes, the player tells `Event::DeviceSound` and the service saves. In the
window another device (not an unknown one) ends a drag, a held key, an open list and "Undo".
Every change the window makes to the equalizer, curve or preamp goes as `Command::SetSound {device,
changes}` (`setSound`): the device the action began on (press, click, chosen file) and what
belongs together in one piece. The window's settings name it as `sound-of` (`{id, unsure}`,
absent for none; `Settings::sound_of`: `eq_device`, else `eq_left`, then unsure). The service
takes all or nothing, and nothing where that device is another; its answer shows what holds. `SetSetting` (command line) is for the
device there now.

**Headphone profiles** (OPRA, #292; `klang-opra`, `library/headphones.rs`). Only with `opra:
true` (off): then `https://opra.roonlabs.net/database_v1.jsonl` (the mirror OPRA's readers are
asked to use; 12.6 MB, 1.2 MB as sent) is loaded at the first search and kept as
`headphones-1.yaml` in the cache; renewed when a search finds it over 30 days old; an old one
stands when that fails or brings under half as many, and asking waits a day then. More than
64 MiB unpacked is refused. The User-Agent is `klang/<version>`; what is typed stays here (the
search is klang's own, `find.rs`: typos, half words, any order, "hd70" for "HD 70"). Taking
the yes back removes the list from disk and memory; so does a start without it. A profile has
its author, `details` (who measured, target curve), preamp and bands; peaks and shelves are
taken (as from a profile file), the first 10 (OPRA lists them by weight), and the rest is said.
Applying one is a `setSound` with the whole `dsp.headphone-curve`: bands, preamp, on, and the
name ("Vendor Model · Author (details)"), kept per device. Bands or preamp of the curve set on
their own drop the name; "Undo" brings the curve before back. The equalizer is not touched. Searches that wait while the list is fetched share that one
request and its failure; after a failure typing asks no more, only "Try again", Enter or opening
the search. The window shows
OPRA, its licence (CC BY-SA 4.0) and the author beside the list and under the curve, each with a button to OPRA on GitHub. The
demo answers with the client's invented headphones. Tests: `klang-opra`, `headphones/tests.rs`,
`core/tests/headphones.rs`, `tst_eq_opra.qml`.

**Settings page**: "Headphones" (`HeadphoneCard.qml`) holds "Listen on", crossfeed, the
headphone curve (`HeadphoneCurve.qml`) and headtracking (`docs/player/status.md`, "The head").
On speakers all but "Listen on" and the button to it is inactive and off; what is kept
returns with headphones.
The curve has a switch (inactive while none is chosen), the profile's name and preamp,
"Profile from file …", "Find a profile …" and "Undo". A file is a headphone profile
(`ParametricEQ.txt`, `dsp/src/eq/file.rs`: `Preamp:` and `Filter n: ON PK|LSC|LS|HSC|HS Fc … Hz
Gain … dB Q …`, a shelf also without Q, `OFF` passed over): it replaces the curve and switches
it on. Refused with a reason: unreadable, over 64 KiB, no filter on, more than 10, another kind,
a broken line. Values beyond the limits (and a preamp outside −30 to +6 dB) are limited and
said; where that would make the curve plus preamp peak higher than the profile's, the preamp is
lowered by as much, down to −30 dB, and said, also where that is not enough (also for OPRA's
profiles). The window reads the file itself (`eqFile(path)`); nothing is fetched. "Find a
profile …" (`HeadphoneSearch.qml`, `HeadphoneHit.qml`, `OpraCredit.qml`) asks the yes, then
searches as one types; "Preview" draws a profile's curve, "Apply" takes it for the device there
when it was chosen, and a switch there takes the yes back. "Equalizer" is a card of its own
(`EqEditor.qml`, `EqGraph.qml`, `eq.js`): switch, up to 10 bands as handles on the frequency
response (drag: frequency and gain; Tab reaches each, arrows move it, Shift in larger steps,
`+`/`-` change Q, Delete removes it), the chosen band's values as fields, presets (Neutral, More
bass, More treble, Voice, Quiet listening; "Undo" brings back what they replaced until the next
change of bands or preamp). A hint if equalizer, curve and preamps together go above 0 dB with
the limiter off. Moving a band sets `dsp.eq.bands` at most every 100 ms. "Output device" (`OutputRow.qml`, `outputs.js`) offers the default device (`output.device` null) and `outputs`, never `alsa:null`; the song plays on there at once. Below it "Exclusive" (`ExclusiveRow.qml`, `output.sharing`): a switch, shown for a device with `exclusive` or while it is on; it says the rate and format once open alone, and why not otherwise, with "Open again" (`reopenOutput`). Test: `tst_exclusive.qml`. While klang plays elsewhere than chosen (`status.output`) the row says where; once the chosen one is listed again it offers "Back to <name>"; with no output open it says so and offers "Open again". "Applies after Connect" only without a player (`connection.player`), not merely without Navidrome. Test: `tst_eq.qml`, `tst_settings.qml`.

**Sound** (all modes share it, settings page): ReplayGain (`loudness`: `off`, `track`,
`album` or `smart` (default); a missing value of one kind is stood in for by the other.
`smart` takes the album's value for a song whose neighbour before or after it in the queue
belongs to it as for gapless transitions, else the track's. It is decided as the song is
placed; what waits to begin is decided again when the queue changes, what has begun keeps
its value until the setting changes, also when an undo or a queue taken up again goes on
with it while it still sounds. A mode's parts get the track's, but the queue's own song. Limit: the first song
keeps the track's value where its neighbour is only seen later: track numbers missing, a
track missing (1, 3, 4), or the neighbour added while it already plays), EQ, compressor, width,
crossfeed, listen on speakers or headphones (binaural), Klangzauber (above), upmix to 2.1–7.1, limiter. **Haptics**: buttplug.io via Intiface follows
`level`/`beats`.
