# klang as a service

Closing the window must not stop the music (LASTENHEFT-ALLTAG). The owner chose a service of
its own over one process that hides its window, and confirmed on 22.12.2026: the layers in
`ARCHITECTURE.md`, and the behaviour below.

| Question | Decided |
|---|---|
| When does the service end? | On "Quit", or after 15 minutes of silence with no window open (an internet radio that is only connecting or retrying is silence). It starts with the window, not at login. |
| The window closes during a mode with its own scene | Blend back to the queue; without one, or if it was silent before the mode, fade to silence (`to_queue(fade)`). |
| Haptics without a window | Pause, and go on when a window is back. |

## The cut

Between `KlangApp` and its core. The service (`klangd`) holds the core with the player, MPRIS,
notifications, haptics, the key store and the symbol in the panel. The window forwards
commands, receives updates, and keeps no player state of its own.

## The wire

- One Unix socket, `$XDG_RUNTIME_DIR/klang/klang.sock` (folder 0700), or `KLANG_SOCKET`; the
  demo has `demo.sock`, so it opens beside the person's klang. Not D-Bus: the settings carry
  the password and the token, and the session bus can be watched.
- One JSON message per line. Requests with an id get one reply; the rest are one-way.
- One ordered stream to the window: `loaded` comes after its property, and an update that
  arrives while the window waits for a reply is kept for the next `poll()`. No signal is
  emitted from inside a call.
- The service never waits for the window. Of levels and status only the newest is kept;
  replies, `loaded` and covers are never dropped. Beats travel as a running total.
- A window that is served is welcomed first. While one is, another waits: the open one is
  asked to come to the front, and once it says it has, the other is told it is taken and ends.
  A window that is closing says nothing; once it is gone, the first one waiting takes its
  place. One that hangs counts as open after 5 s.
- State is replayed to a window that attaches, before anything else: of each kind of state the
  last message (`ledger.rs`: the player's properties, the ids put aside, ready, the haptic
  answer), and the last trouble if no window was there for it. What a load brought is not.
- Inside the service, attached streams are served one after another.
- A window that leaves takes with it its mode's scene (back to the queue), and its loads: those
  that wait for a server are forgotten, those under way do their work and nobody hears of them,
  except of a change to a playlist that failed.
- `start` connects only if that has not happened and no song is heard; `reconnect` always does.

## The end

`host.rs` decides it. The window never waits for klangd.

- A window that leaves is not the end. With no window and no song heard for 15 minutes, the
  service ends; the time counts from the later of the two. No first window within 30 s: too.
  `KLANG_LINGER_S` sets the seconds; `0` ends with the window, playing or not (test runs).
- A new build: klangd notes its program file at its start (path, device, inode, time, length).
  A window that comes while none is open, after that file changed, is not welcomed: klangd
  ends, the window starts the one beside it. With a window open nothing is replaced; then a
  further window of the new build only has to understand the old one's `Taken`.
- Protocol versions: `Welcome` carries `klang_wire::PROTOCOL`. It goes up when a message
  changes so that a side of the version before would misread or reject it (a new variant is
  rejected; an added field that is read over there and has a default here is not). What any
  two versions share never changes: `{"Welcome":{"protocol":N}}` (fields may join), `"MakeWay"`,
  `"Taken"`, and the note's `playing`, `sleep` (`off`, `!left <seconds>`, `song-end`) and
  `on-air` (where a klangd cannot read it or `sleep`, nothing plays by itself). A window that hears an
  older number (a klangd of another folder, or one that did not notice its new build) sends
  `MakeWay`: klangd ends as for a new build, with its note, and the window starts the one
  beside it, once. A greeting it cannot read is a klangd from before protocols: it does not
  know `MakeWay`, and the window says to quit it from the panel symbol. A window that hears a
  newer number leaves that klangd alone and says so (close it and start the newer klang, or
  quit from the panel symbol); so too if the klangd beside it is still older, or does not end
  within 20 s of `MakeWay`.
- The music goes on: a replaced klangd that was heard leaves `<socket>.next` (`playing`, the
  sleep timer). The next one reads and deletes it, and takes it only if it is this user's
  plain file, younger than 30 s. Queue and second come from the queue's file, so the demo,
  which keeps none, stays silent. Of an internet radio it holds the id (`on-air`), never the
  address: the next klangd asks the server for the list, else looks in the kept list of Radio
  Browser (with the person's yes; from disk, however old), and tunes in, or stays silent
  (`docs/player/radio.md`). No note while the sleep timer fades the song out.
- A click on "Raise" while the window is closing: if it leaves within 5 s without saying it
  came, and none waits to take its place, klangd starts a `klang` with that click's token.
- "Quit" (settings, Ctrl+Q, command palette, MPRIS, symbol): an open window is told to close and waited
  for, at most 5 s; newcomers meanwhile are not served, they start a klangd anew.
- "Raise" on the session bus or from the symbol, without a window: klangd starts the
  `klang` beside it. A click on the symbol brings Wayland's activation token
  (`XDG_ACTIVATION_TOKEN`), handed to the started window or over the wire to the open one.
- `Raise` says which form is asked for (`Show`): a click on the symbol the miniplayer
  (`klang --mini --at x,y`), the menu's "Open window", the session bus and a second klang the
  window. An open window program decides itself (`Windows.qml`): a click opens or closes the
  miniplayer, also beside the big window; `Show` window brings the big one, and the miniplayer
  goes. While a started window has not come, no second miniplayer is started: as a second
  window it would open the big one.
- A signal ends it at once.

## Steps

Each leaves a working player.

1. **The wire inside one process.** Done: the core on its own thread behind a socket pair.
2. **Attaching is not connecting.** Done: the service outlives a window (the app still has one).
3. **Two processes.** Done: `klangd` from `crates/daemon`, one instance per socket (file lock),
   ends on SIGTERM or when no window comes; a crash on either side; a second window raises the
   first. Each test run has its own socket.
4. **Closing the window keeps playing.**
   - 4a. Done: the idle end, "Quit", "Raise" without a window.
   - 4b. Done: the symbol in the panel (`panel.rs`, StatusNotifierItem): a click opens the
     miniplayer, a middle click pauses, its menu opens the window, skips and quits.
5. Done: **a new build replaces the running service**, the music goes on after a short gap.
6. **Haptics pause without a window.** Done with 4a: `window_left` lets them rest, the next
   window lets them follow again.
