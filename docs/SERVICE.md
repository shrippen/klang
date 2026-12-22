# klang as a service

Closing the window must not stop the music (LASTENHEFT-ALLTAG). The owner chose a service of
its own over one process that hides its window, and confirmed on 22.12.2026: the layers in
`ARCHITECTURE.md`, and the behaviour below.

| Question | Decided |
|---|---|
| When does the service end? | On "Quit", or after 15 minutes of silence with no window open. It starts with the window, not at login. |
| The window closes during a mode with its own scene | Blend back to the queue; without one, fade to silence (`to_queue(fade)`). |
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
  A window that is closing says nothing; its end ends the other's stream too, which then
  tries again and gets a klangd of its own. One that hangs counts as open after 5 s.
- State is replayed to a window that attaches, before anything else: of each kind of state the
  last message (`ledger.rs`: the player's properties, the ids put aside, ready, the haptic
  answer), and the last trouble if no window was there for it. What a load brought is not.
- Inside the service, attached streams are served one after another.
- A window that leaves takes with it its mode's scene (back to the queue), and its loads: those
  that wait for a server are forgotten, those under way do their work and nobody hears of them,
  except of a change to a playlist that failed.
- `start` connects only if that has not happened and no song is heard; `reconnect` always does.

## Steps

Each leaves a working player.

1. **The wire inside one process.** Done: the core on its own thread behind a socket pair.
2. **Attaching is not connecting.** Done: the service outlives a window (the app still has one).
3. **Two processes.** Done: `klangd` from `crates/daemon`, one instance per socket (file lock),
   ends on SIGTERM, when its window leaves or when none comes; a crash on either side; a second
   window raises the first. Each test run has its own socket. Closing the window still ends the
   service.
4. **The symbol in the panel; closing the window keeps playing.** The idle end.
5. **A new build replaces the running service**, the music goes on after a short gap.
6. **Haptics pause without a window.**
