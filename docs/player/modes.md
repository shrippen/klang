# Modes and sound

| Call on `app` | What is heard |
|---|---|
| `scene(json, fade)` | A mode's own scene: `[{id, gain, start, once, place: {x, y, z}, strip: {bass, mid, high, highpass, lowpass}}]`, all but `id` optional (a looping, flat voice at full level; pass `gain` explicitly); each song once (the first part counts). Levels glide over `fade` s; a song left out fades out. Call it as often as you like (Wetter: 4×/s); unchanged parts keep singing. Each part may play once (it leaves at its end), sound from a place around the listener (metres, +y ahead, +x right) and through its own strip (dB, Hz). Parts sounding keep playing and move. A part played once stays over while the mode keeps listing it; left out once and listed again, it plays anew. A scene replaces a song `play` or `fadeTo` started: it leaves, the parts begin as sources of their own (from their `start`); a part naming that song keeps it and plays on instead of restarting. |
| `toQueue(fade)` | Ends a mode's scene: over `fade` s its voices give way to the queue's song, from the second it waits at; a pause stays, and so does silence: a queue that did not play as the first mode opened does not start. Voices still loading never sing. A song asked for before the scene still comes (and ends a pause if it would have, unless paused again since), as does the one after a song that ended under it or just before, or that a skip went to. After a scene whose sounds all broke, the queue comes back as if they still sounded. Else, if no voice sounded yet, what plays goes on and silence stays; a queue played to its end does not begin again. Over an internet radio it comes back to that. Nothing without a scene: a station stays. `PlayerPage` calls it when it opens, the window as a `queue` mode does while music plays or waits under a mode. |
| `ambience(mode, fade)` | The mode's own sound (`klang_dsp::ambience`, a generated loop, rendered once into the cache folder `ambience-1/<mode>.wav`), faded in over `fade` seconds as a scene of one looping part; the window asks as it makes a mode's page (not for the player, not when the settings close) if the mode opens with it (below, "Opening a mode"), 1.5 s. It is no song: `status.song` is null, `status.ambience` names the mode; no history, no scrobble. Every other play command, a `scene` with parts and `toQueue` end it (an empty `scene` leaves it). The queue waits; `toQueue` brings it back as it was: playing, paused, or silent. A mode without a sound ends the scene before. A sound that will not play even when made anew, or cannot be made anew, is told as `Trouble`, not `Failed`, and the music comes back at once, as with `toQueue`. A first render that fails is only logged. `resume()` brings a waiting song back over 1.5 s. The files (about 3.6 MB each) do not count towards `audio_gb`. Setting `ambience` (default true; off: the call does nothing, and a sounding one ends). Asked before `ready`, it is dropped: for the mode a window opens in, it waits for the player and asks only while nothing plays, so the music goes on when the window comes back. |

## Opening a mode

Each mode's `opens` in `modes.yaml` says what is heard as it opens (`ShellWindow`). With
nothing playing (silence, the music paused, or either before the mode one comes from) every mode
begins with its ambience.

| `opens` | A song plays, or waits under a mode's ambience or scene | Modes |
|---|---|---|
| `queue` | Song and queue (or internet radio) go on until one chooses something in the mode; a waiting queue comes back by `toQueue(1.5)`, paused if the person paused under the mode. | linie, theke, block, garten, haut, puls, deck, bruecke, bonsai, bohrkern, satz, haiku, tusche, bildhoeren, sternbild, fahrzeit, dieeine, globus |
| `song` | The song is the mode's first voice (`ModePage.carried`), the queue waits: the first `scene` names it, so it plays on without a restart. Under an ambience: `toQueue(1.5)` first; paused there: the ambience. If the song ends before the scene is ready, the next one is taken along (its neighbours are chance unless the catalog happens to hold it). | atemzug, lauschen, schaerfe, webstuhl, dirigent, pendel |
| `ambience` | The ambience. | wetter, fenster, feuer, klangkarte, treppenhaus, flur, funkpeilung, ouija, warp, echolot, geiger |

A `song` mode asks its catalog with the song in it (`askCatalog`); unknown to AudioMuse it is
still the first voice, among neighbours of a random song. Without a catalog it
just plays on. Lauschen faces it, Schärfe has it in focus, Webstuhl's first thread and
Pendelwelle hold it alone until one weaves or swings, Atemzug leaves it unchanged until the
first breath. Satz lets its sentence drift, and so changes the queue, only once one has turned
a word or played from it.

The mode a window opens in takes nothing along: the music goes on as before.
