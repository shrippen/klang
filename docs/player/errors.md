# Failures

## When things fail

- **No server set up** (a first start): the player shows a greeting instead of its cards
  (`Welcome.qml`: address, user, password, "Connect", a way to the settings; the rows are the
  settings page's own). It stays while a server is tried out and goes once Navidrome answered;
  a server that is only away is no first start. "Navidrome is not set up" shows on no
  banner; loads fail with it, which `LoadState` and the miniplayer show as "No server yet",
  and no queue is asked of a server. Tab shortcuts and the command palette are off
  meanwhile. Test: `tst_firstrun.qml`.
- **No key store** (no `org.freedesktop.secrets`, or it stays locked): the settings file
  holds, the secrets are missing, and the person reads that the password needs KWallet, GNOME
  Keyring or the like; the password and token fields say a typed one may hold only until
  klang ends. It is kept in memory, never in a file; once the store opens, the next change or
  "Connect" stores it, and until then `trouble` says so. A field left unchanged sends nothing.
- **"Connect" (`reconnect()`) reads the settings file and the key store anew** and tells
  `settings`. What was changed in the window and is not saved wins and is saved then; all else
  is as the file and the store have it. Address, user and password (AudioMuse-AI: address and
  token) go together, as an account: where the window's is another than the file's, all of it
  is as the window showed it, an empty password too; one typed where no address was shown (file
  not read) is dropped. A typed field emptied again counts as not typed and deletes nothing.
  With the store shut the secret known for the same account holds. An address or user changed
  leaves the stored secret with the earlier account until one is stored for the new: the file says
  whose it is (`password-of`, `token-of`), and it is neither shown nor sent until that account
  is set again or a new one is typed. The store may ask the person first: `connection` says
  `checking` meanwhile, and what is set is saved once it answers (`klangd` ended before that: lost). `settings.read` counts the
  readings; the fields then show what was read, except one being typed in (`SentField.qml`). A file that is not readable now changes no
  setting. Test: `core/tests/reread.rs`.
- **The settings file** is `read`, `held` (a secret in it and no key store: its settings hold,
  nothing is written) or `unread` (a mistake in it: the defaults stand, after a "Connect" the
  settings of before; nothing is written);
  `connection.file` carries the last two with their path. Only `unread` turns a missing
  address into the problem `unread`; else it is a first start, greeted.
- **Why nothing loads** is in `trouble`: the server's reason or the key store's, or that the
  file is not read; told after every check, and a saved change leaves it there. A save that
  failed is said before the server's reason and taken back by the next that works. A later message takes its place until then,
  also the engine's, such as "no sound device" at a start without one. `troubles.js` words it
  for the banner, `LoadState`, Theke and Haut.
- **The banner** shows `trouble`, and beside it always the file's sentence while the file is
  not written. Closed, it stays closed on the pages and windows opened after; one already open
  elsewhere stays. It comes back when a trouble is told again or there are other words. Test:
  `every_start_names_why_nothing_loads`, `tst_firstrun.qml`, `tst_modes_theke.qml`,
  `the_same_trouble_told_again_is_heard`.
- **No sound device** at the start: the player opens all the same, silent, and asks as after
  a loss (the chosen device, then the default). One that comes later is taken by "Open
  again" or by choosing it in the settings; it is not noticed by itself. Only where there is
  no device does the sentence say so; other failures keep their reason. `klang-cli play` ends
  with the reason and code 1 instead. Test: `crates/engine/tests/no_device.rs`.
- A song that cannot be downloaded or played is reported in `trouble` (event `Failed`).
- Each song is downloaded once however many ask (`crates/player/src/cache.rs`). A file
  being written has a marker `<file>.loading` beside it: trimming leaves it, one found at
  start (a crash) is deleted, a failed download leaves neither.
- A download that breaks after the song began (see `docs/player/play.md`) fails that song like one that
  cannot be played; the cache drops the half file.
- A voice whose cached file will not play is fetched again quietly; fresh and still
  unplayable it is reported and left out.
