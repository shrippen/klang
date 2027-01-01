# Window, keys and look

| Call on `app` | What is heard |
|---|---|
| `setWindowActive(active)` | `Main.qml` tells whether the window is the active one (`onActiveChanged`). While it is not, a new song gives a desktop notification (see `docs/player/status.md`, "Notification"). Until told, the window counts as active. |
| `setWindowMini()` | `Windows.qml` tells that the miniplayer is the only window (beside the big one that one counts): no notice for a new song while it is open, none that klang plays on when it closes. |

## Getting around

No toolbar, no side menu. Every mode is listed in the player's tab "Modes"; a gear beside the
tabs (every tab, narrow and wide) opens the settings.

A mode fills the window. Its bar (`ModeBar.qml`, at the top) has: back to the player, every
other mode (a list, the open one marked), the song, pause/play, volume, "The idea", settings.
Under an ambience with a song waiting, pause/play is "Play": `toQueue(1.5)` and `resume()`, the
music goes on inside the mode; with nothing waiting it pauses the ambience.
It shows for 3 s when the page opens, then when the pointer or a finger comes near the top
edge and on Esc or F10 (focus on back; Esc again goes to the player); 2.5 s after the last of
these it goes, unless the pointer or the focus is on it or its list or the idea is open. While
a mouse button is held on the mode it is away. A mode the pointer plays, or with what one
watches at the top (`byPointer: true` on its `ModePage`: Geiger, Ouija, Ink, Weather, Constellation,
Bridge, Radio direction finder, Pulse, Journey time, Line, Bonsai, Tenement, Globe), gets it by mouse or
finger only at the very edge. What a mode says at its top starts at `headRoom`, below the bar. A mode that uses Esc keeps it (F10 brings the bar there too), except with the focus on the bar. A
click or Tab never takes the keys from the mode for good. Narrow, the song's title goes first,
then the buttons' names. Ctrl+Right/Left, Ctrl+Up/Down and Ctrl+, work in a mode as in the player.

The settings lie over the page one came from: their back button or Esc returns there. Last on
them: "Quit klang".

**The head in "Jetzt".** Beside the song's name (`HeadKeys.qml`), what is used most first: heart,
cover/lyrics/visualizer (`read`), booklet (wide window), "add" (a station's song), Klangzauber,
sleep timer, the headphones (`HeadphoneButton.qml`), the way of the sound (a station), tempo
(where it can be changed). More than three stand in two rows, the shorter one centred, so no
button stands alone and the name keeps the room. A sign in the headphones' corner says that the
camera is on or has lost the head; a click opens the panel.
Test: `tst_head.qml`.

**Running names** (`KanteRunningText`, in `NowLine`: "Jetzt", the miniplayer and the modes that
show `NowLine`). A title or "artist · album" too long for its place runs to its end and back,
eased, waiting 2.5 s at either end, with a soft edge (hard with Qt's software renderer); title
and artist take turns, the title first with every song. Its beginning is shown first, also of a
name written right to left; a line break counts as a space. A title of two lines runs, in one,
only where the two would cut it. It
stands under the pointer or a finger, scrolled out of sight and in a hidden window; with reduced
motion it is cut with "…" as before and the tooltip has it whole. Standing or waiting it draws
no frames. Test: `tst_running.qml`.

**Length or time left.** A click (Space, Enter) on the length beside the seek line, in "Jetzt"
and the miniplayer, shows the time left ("−3:00") and back; kept as the setting `time-left`.
The time left is clock time: at 150 % tempo three minutes of song are "−2:00". Not for an
internet radio ("Live") or a length not known. Test: `tst_seek.qml`.

Every view scrolls as KDE's programs do (`Wheel.qml`; test `tst_wheel.qml`): a wheel notch is
the system's lines, a mouse drag does not scroll, touch does, Ctrl or Shift and the wheel scroll
a page. Over a slider, drop-down or number field on a scrolling page the wheel scrolls the page
and changes nothing (the desktop's style would turn them; Kante's `KanteComboBox` and `KanteSpinBox` say no); on the
player's volume it sets the volume. Rows that go sideways (kept filters, woodpile, platform,
Line's map) are turned sideways by the wheel (`SideWheel.qml`). Exceptions: the modes Satz,
Die Eine, Bohrkern and Garten use Kante's scroll area (its own glide, no finger scrolling, no
paging with Ctrl or Shift), and the command palette's list is Kante's own.

The lists that grow long (queue, playlist, listening history, search, albums) keep Kante's bar
at the right while they are longer than the view: its handle shows length and place, dragging it
goes anywhere, a click beside it pages. Home and End, with the keys in the list, go to its top
and end. Queue, playlist, history and albums reuse their rows while scrolling, search does not:
a press that is still held when its row is reused does nothing. A dragged song of the queue can
be taken far, at the edge or with the wheel (`tst_long_lists.qml`).

## One window

The window keeps what it remembers (last mode, visualizer, lyrics lines, album filters, Milkdrop's choices,
what modes keep) in `window.conf` beside `settings.yaml` (`$XDG_CONFIG_HOME/klang`, else
`~/.config/klang`; an empty or relative value counts as unset), the demo in `window-demo.conf`
(`crates/ui/src/memory.rs`; tests `tst_memory.qml`, `memory/tests.rs`). `KlangApp.memoryFile`
names it; every QML `Settings` takes it as `location`. Coming from a build before 0.1:
`tools/migrate-0.1.py`, which `start.sh` runs (it names favourites by content where the preset is
still there).

klang opens once: starting it again raises the open window and ends. The demo counts for itself. The player runs in
`klangd`, which the window starts (`docs/SERVICE.md`). Closing the window keeps the music
playing. klang ends on "Quit" (`quit()`: the settings' button, Ctrl+Q, the command
palette, the desktop's media controls, the symbol in the panel) or after 15 minutes of
silence with no window open.

After a new build, the next window opened while none is open replaces the running `klangd`:
a song that was heard goes on after a short gap, with its sleep timer (not in the demo, which
keeps no queue); so does an internet radio. A window that meets an older
`klangd` of another protocol version replaces it the same way, also without a new build; one
that meets a newer one leaves it and says how to go on (`docs/SERVICE.md`).

While klang runs it has a symbol in the panel (klang's own icons, playing and paused, written at
`klangd`'s start to `icons` in the cache folder; the theme's if that fails): its tooltip names the song; a left click opens
or closes the miniplayer (also beside the big window), a middle click plays or
pauses. Its menu, German or English by the locale: the song, open the window, pause or play,
next, previous, quit. Without a panel klang runs as ever.

### Miniplayer

The window program as `klang --mini` (`--at x,y`: the click): cover, title, artist, a plain
seek line, back, play/pause, next, volume, heart, sleep timer, and "Open the window"; with
nothing on only "Nothing on" ("No server yet" without a server) and that button. It is shown once whole: after the first status,
with the cover (waited for 300 ms at most), after 1.5 s in any case, and fades in (reduced
motion: at once). With an internet radio it shows the station as "Jetzt" does (`docs/player/radio.md`). While a song is on its size stays: two title lines are held, the sleep
timer's rest stands beside its button, trouble lies over the card, and a moment without a song
does not show. It sits in the corner beside the click (without one: bottom right). On Wayland
it is a layer surface (`layer-shell-qt`, optional) on the screen the compositor takes as
active, the pointer's; elsewhere a small frameless window on the click's screen, else the
primary one. It wears the style chosen in the settings and knows the player's keys for play,
next, back and volume. It closes on Esc, on a second click on the symbol and when it loses the
focus (it stays hidden 400 ms, so the click that took the focus does not open it again).

One window program holds the big window, the miniplayer, or both (`Windows.qml`). With the big
window open, closing the miniplayer closes only that; "Open the window" brings the big one to
the front; closing the big window keeps the miniplayer (a mode's scene blends back to the
queue). "Open the window", the menu's entry, MPRIS "Raise" and a second start of klang bring
the big window and close the miniplayer. Tests: `tst_mini.qml`, `tst_mini_windows.qml`.

## Look

Settings → Look → Style: System, Kante, Kante Light (Kante's shapes in the desktop's colours) or
Own. The choice is `theme.style` (below; one unknown shows as Kante and stays as written). Own is Kante in the person's colours,
`theme` in the settings file, applied at once in the big window and the miniplayer:

| Key | Values (first: default) |
|---|---|
| `theme.style` | `system`, `kante` (default), `kante-light`, `own` |
| `theme.brightness` | `dark`, `light`; holds whatever the desktop's scheme is |
| `theme.accent` | `yellow`, `orange`, `red`, `violet`, `blue`, `turquoise`, `green` (Kante's; one unknown shows Kante's own) |
| `theme.tone` | `warm`, `neutral`, `cool`, `green`: tints the surfaces |
| `theme.from` | `chosen`, `cover`: the accent is the cover's strong colour (of what the player's card shows), fading to the next; at once with reduced motion or no window to be seen. A grey, black, white or missing cover, and nothing on: `theme.accent`. Until the next cover is known the colour before stays, at most 4 s (`OwnTheme.qml`, `CoverAccent.qml`) |
| `theme.scheme` | "" (none), `catppuccin-mocha`, `catppuccin-latte`, `nord`, `tokyo-night`, `dracula`, `solarized-dark`, `solarized-light` (`theme.js`, official palettes) |

"Colour scheme" fills brightness and accent and sets `theme.scheme`, whose grounds and text
colours klang lays over Kante's roles (moved in lightness only where they would not read, the
signal colours too);
`theme.tone` rests meanwhile. Choosing a brightness or tone ends the scheme; the accent stays
free. A scheme of the other brightness, or one unknown, is not worn.

An unknown value or a `theme` that is no map reads as the default. The player's card takes on
its cover's colour only as far as what stands on it stays readable, by the same rule in every
style: text, muted and accent text 4.5:1 and the accent's fill, or as much as the untinted card
gives where that is less. In System and Kante Light the cover is mixed into the card as it is
seen (the desktop's card is a sheer film of the text's colour).
Kante moves an accent in lightness where it would not read. Modes with colours of their own and
the visualizers keep them. Test: `tst_own_theme.qml`.
