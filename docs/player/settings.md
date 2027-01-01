# Settings and files

| Call on `app` | What is heard |
|---|---|
| `setSetting(key, value)` | One setting (`output.volume`, `mix.mode`, …), saved and handed to the player, which applies at once what changed: output device, sharing and layout (the song plays on), volume, sound, loudness (the song plays on, its level glides there), mix, haptics prefs (servers and cache on the next start). Transfer: `transcode` is `{format: original|opus|mp3, kbps}` (default original; a missing key keeps it): the stream call then carries Subsonic `format` and `maxBitRate`, the original sends neither. It applies to songs fetched after the change; files kept stay. A transcode is cached under its own key (`<id>~opus128.opus`), so it is never taken for the original and back. `output.sharing` is `"shared"` (default; a missing key too) or `"exclusive"`: the chosen device is opened alone, as `reopenOutput` and the start do. The default device (`output.device` null) is always shared; the value is kept. `output.rates` is `"follow"` (default; a missing key too) or `"fixed"` and counts only for a card had alone: with `follow` it takes each song's rate between two songs, with `fixed` it keeps one and the others are converted. A change opens a card had alone anew (a short silence, also mid-song; to `follow` it keeps the rate it runs at until the next song); a card refused or given to another program is not asked for again. The settings page has the switch "Always convert" under "Exclusive", only while that is on (test `tst_exclusive.qml`). The settings page row "Transfer" offers Original, Opus 128, Opus 192, MP3 320 (`SettingsPage.qml`, test `tst_settings.qml`). The demo ignores it. `theme.*` is the window's look: its style and the colours of "Own" (`docs/player/window.md`, "Look"); the player ignores it. `output.heard` follows by itself: the last volume above silence, what unmuting goes back to. `value` is JSON text: `JSON.stringify(0.8)`, `JSON.stringify("smart")`. |

What a later klang may write into a choice and this one does not know never costs the file,
whatever its shape (a word, a number, a list, a map, a YAML tag): it reads as the default. So in
the queue (`guests`, `by`, `repeat`, a guest's reason, then shown as "from the DJ"; `begun.yaml`
too) and in every choice of `settings.yaml`. The log says that a value was left aside, not which
(`klang_dsp::known`; `theme` says nothing). Only the file is read so: `setSetting` with a value
klang does not know fails (`theme` takes it and shows the default). A value of the wrong kind
where a number or a text is meant still makes the file unreadable. Not so a camera's middle
(`head.middles`): one that cannot be read is left aside alone, a `middles` of another shape as
a whole.

Saving `settings.yaml` keeps what klang does not know there (`settings/merge.rs`): names on any
level, and an unknown word of a choice until the person changes that very setting. Another shape
(a number, a list, a tag) is not kept. An unknown name in an equalizer band stays only while that
band is unchanged and no other is its equal. A camera's middle klang cannot read stays too,
until one is set for that camera. Nothing that may hold a password or token is kept;
neither are tags on names, names that are no text, or comments, nor what stands in one section
with them. An unknown number is written as YAML reads it (`1.10` becomes `1.1`); a number beyond 64 bits or a name
twice loses everything unknown. The queue's files keep nothing unknown.

A file klang cannot read is set aside (`….yaml.unreadable`, a further one with its time in the
name), never over one set aside before.

Of the files klang writes only `stations.yaml` names its version; one without is of 0.1.

Which device the sound in `settings.yaml` belongs to is state, kept in `eq-device.yaml` beside
`history.yaml` (`docs/player/sound.md`).
