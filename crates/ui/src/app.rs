//! klang as a QObject for QML. Views are JSON properties; QML polls about 30 times a
//! second, which drains the player's levels and events. Everything slow (servers, the
//! catalog) runs in the background and arrives through `poll`.
//!
//! ```text
//!   QML ──invokables──▶ KlangApp ══ Link ══▶ service: Core ──▶ klang-player
//!   QML ◀──properties── KlangApp ◀══ poll(): levels, events, finished loads
//! ```
//!
//! `══` is the wire of `klang-wire`, a Unix socket; the service is a process of its own,
//! `klangd`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// {song, next: {song, made}, position, length, paused, sleep, repeat, undo, mixing, layout}; song is null when idle.
        #[qproperty(QString, status)]
        /// {playing: key|null, waits: seconds|null, entries: [{key, broken, song}]}: the songs
        /// played and to come; `waits` while the queue is silent, where it goes on.
        #[qproperty(QString, queue)]
        /// Queues put on with `playFrom` and left before their end, newest first:
        /// [{id, kind: "album"|"radio"|"songs", count, named, song, position}].
        #[qproperty(QString, begun)]
        /// Loudness of the music now, 0 to about 1, as it reaches the ear.
        #[qproperty(f64, level)]
        #[qproperty(f64, low)]
        #[qproperty(f64, mid)]
        #[qproperty(f64, high)]
        /// Counts up by one on every beat heard.
        #[qproperty(i32, beats)]
        /// 32 values 0..1 from 30 Hz to 16 kHz.
        #[qproperty(QString, spectrum)]
        /// [{id, title, artist, album, albumId, year, genre, duration, energy, valence, bpm}].
        #[qproperty(QString, catalog)]
        /// [{id, name, artist, year, genre, duration, plays, lastDays, starred, songs: [...]}].
        #[qproperty(QString, shelf)]
        /// [{year, albumId, album, artist, hours}].
        #[qproperty(QString, history)]
        /// Songs for the last description, same shape as the catalog's songs.
        #[qproperty(QString, described)]
        /// What the last `find` found: {songs, albums, artists}.
        #[qproperty(QString, found)]
        /// The last page of `loadAlbums`: albums as in `shelf`, their `songs` empty.
        #[qproperty(QString, albums)]
        /// The genres of the last `loadGenres`: [{name, albums}], `albums` their album count.
        #[qproperty(QString, genres)]
        /// The artist of the last `loadArtist`: {id, name, count, cover, albums, bio,
        /// similar: [{id, name, cover}], top: [song]}.
        #[qproperty(QString, artist)]
        /// The playlists of the last `loadPlaylists`: [{id, name, comment, owner, count,
        /// duration, cover, readonly}].
        #[qproperty(QString, playlists)]
        /// The playlist of the last `loadPlaylist`: as above, plus `songs` as in `catalog`.
        #[qproperty(QString, playlist)]
        /// The albums of the last `loadPicks`, as in `albums`, each with its `reason`: often,
        /// longAgo, barely.
        #[qproperty(QString, picks)]
        /// What the last `loadLately` brought: {heard, added}, albums as in `albums`.
        #[qproperty(QString, lately)]
        /// The albums of the last `loadLater` (put aside to hear later, newest first), as in
        /// `albums`.
        #[qproperty(QString, later)]
        /// The ids of all albums put aside, newest first: [id].
        #[qproperty(QString, later_ids, cxx_name = "laterIds")]
        /// The albums of the last `loadUnheard`, as in `albums`: often played, not for long.
        #[qproperty(QString, unheard)]
        /// The words of the last `loadLyrics`: {id, lines: [{at, text}]}; `id` is the song's,
        /// `at` the second a line is sung at, null in a text without times.
        #[qproperty(QString, lyrics)]
        /// The loudness of the last `loadWave`: {id, points: [0..1]}; `id` is the song's.
        #[qproperty(QString, wave)]
        /// The notes of the last `loadAlbumNotes`: {id, notes}; `id` is the album's.
        #[qproperty(QString, album_notes, cxx_name = "albumNotes")]
        /// {id: {starred, rating}}: hearts and stars that lie over what the songs and albums
        /// above say of themselves; what is missing here is as they say.
        #[qproperty(QString, marks)]
        /// The last thing that went wrong, for the person; empty when all is well.
        #[qproperty(QString, trouble)]
        /// The player is open (servers and sound device).
        #[qproperty(bool, ready)]
        /// AudioMuse-AI is there (text search, radio).
        #[qproperty(bool, muse)]
        /// A build with the demo; never a package.
        #[qproperty(bool, demo_build, cxx_name = "demoBuild")]
        /// How each server answered the last connect: {navidrome, audiomuse, player}, each
        /// {state: checking|ok|off|failed, problem, detail}; haptik: {state: failed, problem}.
        #[qproperty(QString, connection)]
        /// The settings every mode shares, as the settings file holds them.
        #[qproperty(QString, settings)]
        type KlangApp = super::KlangAppRust;

        /// Asks each server, then opens the player (or the demo library with --demo); nothing
        /// if that is done, under way, or a song is heard.
        #[qinvokable]
        fn start(self: Pin<&mut KlangApp>);

        /// As `start`, but always anew: what plays stops.
        #[qinvokable]
        fn reconnect(self: Pin<&mut KlangApp>);

        /// This is the miniplayer: no song notice beside it, no "klang plays on" after it.
        #[qinvokable]
        #[cxx_name = "setWindowMini"]
        fn set_window_mini(self: Pin<&mut KlangApp>);

        /// The answer to `raiseAsked` of a window that is open: until it comes, a second
        /// klang waits to learn whether it may end.
        #[qinvokable]
        fn raised(self: Pin<&mut KlangApp>);

        /// Ends klang, the service too: without it the music plays on after the window.
        #[qinvokable]
        fn quit(self: Pin<&mut KlangApp>);

        /// Connects the haptics to the Intiface address in the settings (empty: off).
        #[qinvokable]
        #[cxx_name = "connectHaptik"]
        fn connect_haptik(self: Pin<&mut KlangApp>);

        /// Drains levels, events and finished loads into the properties.
        #[qinvokable]
        fn poll(self: Pin<&mut KlangApp>);

        /// Every load returns an id; when it ends, `loaded` reports it once (see docs/PLAYER.md).
        #[qinvokable]
        #[cxx_name = "loadCatalog"]
        fn load_catalog(self: Pin<&mut KlangApp>, count: i32) -> i32;

        /// The catalog for exactly these songs (JSON array of ids the app has seen).
        #[qinvokable]
        #[cxx_name = "loadSounds"]
        fn load_sounds(self: Pin<&mut KlangApp>, ids: &QString) -> i32;

        /// `order`: frequent, recent, newest, random, starred, name.
        #[qinvokable]
        #[cxx_name = "loadShelf"]
        fn load_shelf(self: Pin<&mut KlangApp>, order: &QString, count: i32) -> i32;

        /// One album by its id, into `shelf` (which then holds only it).
        #[qinvokable]
        #[cxx_name = "loadAlbum"]
        fn load_album(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        #[qinvokable]
        #[cxx_name = "loadHistory"]
        fn load_history(self: Pin<&mut KlangApp>) -> i32;

        /// Songs for a description, into `described`.
        #[qinvokable]
        fn describe(self: Pin<&mut KlangApp>, text: &QString, count: i32) -> i32;

        /// Songs, albums and artists for what was typed, up to `count` of each, into `found`.
        #[qinvokable]
        fn find(self: Pin<&mut KlangApp>, text: &QString, count: i32) -> i32;

        /// `count` albums in `order` (as in `loadShelf`, or `artist`, `highest`, `genre:<name>`,
        /// `years:<from>:<to>`, newest first if `from` is the later) from the one at `offset`
        /// on, into `albums`: one request, for lists that grow as they are scrolled.
        #[qinvokable]
        #[cxx_name = "loadAlbums"]
        fn load_albums(self: Pin<&mut KlangApp>, order: &QString, count: i32, offset: i32) -> i32;

        /// An artist and their albums, into `artist`.
        #[qinvokable]
        #[cxx_name = "loadArtist"]
        fn load_artist(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The library's genres, into `genres`; to filter `loadAlbums` by.
        #[qinvokable]
        #[cxx_name = "loadGenres"]
        fn load_genres(self: Pin<&mut KlangApp>) -> i32;

        /// The person's playlists, into `playlists`.
        #[qinvokable]
        #[cxx_name = "loadPlaylists"]
        fn load_playlists(self: Pin<&mut KlangApp>) -> i32;

        /// A playlist with its songs, into `playlist`.
        #[qinvokable]
        #[cxx_name = "loadPlaylist"]
        fn load_playlist(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// Appends the songs of `ids` (a JSON array) to the playlist `id`. Ends in `loaded`,
        /// kind `toPlaylist`; a failure is also `trouble`.
        #[qinvokable]
        #[cxx_name = "addToPlaylist"]
        fn add_to_playlist(self: Pin<&mut KlangApp>, id: &QString, ids: &QString) -> i32;

        /// Makes a playlist called `name` of the songs of `ids` (a JSON array); ends as
        /// `addToPlaylist` does.
        #[qinvokable]
        #[cxx_name = "newPlaylist"]
        fn new_playlist(self: Pin<&mut KlangApp>, name: &QString, ids: &QString) -> i32;

        // Edit a playlist; each ends like `addToPlaylist` (`loaded`, kind `toPlaylist`).
        // `at`, `from`, `to`: places in the playlist from 0, `to` as after the move; `sid`
        // is the id of the song at `at`/`from`: a changed list refuses (`failed`).
        #[qinvokable]
        #[cxx_name = "renamePlaylist"]
        fn rename_playlist(self: Pin<&mut KlangApp>, id: &QString, name: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "deletePlaylist"]
        fn delete_playlist(self: Pin<&mut KlangApp>, id: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "removeFromPlaylist"]
        fn pl_remove(self: Pin<&mut KlangApp>, id: &QString, at: i32, sid: &QString) -> i32;
        #[qinvokable]
        #[cxx_name = "movePlaylistSong"]
        fn pl_move(
            self: Pin<&mut KlangApp>,
            id: &QString,
            from: i32,
            to: i32,
            sid: &QString,
        ) -> i32;

        /// Up to three albums to put on today, into `picks`.
        #[qinvokable]
        #[cxx_name = "loadPicks"]
        fn load_picks(self: Pin<&mut KlangApp>) -> i32;

        /// `count` albums each, heard last and added last, into `lately`.
        #[qinvokable]
        #[cxx_name = "loadLately"]
        fn load_lately(self: Pin<&mut KlangApp>, count: i32) -> i32;

        /// The albums put aside to hear later, into `later` (and `laterIds`).
        #[qinvokable]
        #[cxx_name = "loadLater"]
        fn load_later(self: Pin<&mut KlangApp>) -> i32;

        /// Puts an album aside to hear later; `laterIds` follows at once.
        #[qinvokable]
        #[cxx_name = "noteLater"]
        fn note_later(self: Pin<&mut KlangApp>, id: &QString);

        /// Takes an album off the list to hear later.
        #[qinvokable]
        #[cxx_name = "unnoteLater"]
        fn unnote_later(self: Pin<&mut KlangApp>, id: &QString);
        /// Up to `count` often played albums not played for 180 days, most played first, into
        /// `unheard`.
        #[qinvokable]
        #[cxx_name = "loadUnheard"]
        fn load_unheard(self: Pin<&mut KlangApp>, count: i32) -> i32;

        /// The words of a song, into `lyrics`; `empty` if the server has none.
        #[qinvokable]
        #[cxx_name = "loadLyrics"]
        fn load_lyrics(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The notes on an album, into `albumNotes`; `empty` if the server has none or
        /// does not say.
        #[qinvokable]
        #[cxx_name = "loadAlbumNotes"]
        fn load_album_notes(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The waveform of a song, into `wave`: needs the whole file, so it can take as long
        /// as a download; `failed` if the file does not decode.
        #[qinvokable]
        #[cxx_name = "loadWave"]
        fn load_wave(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// A load ended, once per load. `kind`: catalog, shelf, album, history, describe, find,
        /// albums, genres, artist, playlists, playlist, toPlaylist, picks, lately, later, unheard, lyrics, albumNotes, wave, radio.
        /// `outcome`: ok, empty (ok, nothing came), failed (`reason` says why), replaced (a
        /// newer load of the same kind took its place). The property of the load
        /// is set before this is emitted.
        #[qsignal]
        fn loaded(
            self: Pin<&mut KlangApp>,
            id: i32,
            kind: QString,
            outcome: QString,
            reason: QString,
        );
    }

    // Cover pictures.
    extern "RustQt" {
        /// The `file://` URL of the cover `id` (a song's or album's `cover`) at `size` pixels
        /// if this session loaded it, else "" and a background load that ends in
        /// `coverReady`, once per load (soon, if the file is kept from an earlier session).
        /// A `size` below 1 (no layout yet) is no picture and loads nothing. A load asked
        /// for while it runs or after it failed starts nothing: a failed cover is asked of
        /// the server again after `start()`.
        #[qinvokable]
        fn cover(self: Pin<&mut KlangApp>, id: &QString, size: i32) -> QString;

        /// A cover load ended; `url` is "" when it failed (only logged, never `trouble`).
        #[qsignal]
        #[cxx_name = "coverReady"]
        fn cover_ready(self: Pin<&mut KlangApp>, id: QString, size: i32, url: QString);
    }

    // Hearts and stars, kept by the server. `what`: "song" or "album".
    extern "RustQt" {
        #[qinvokable]
        fn star(self: Pin<&mut KlangApp>, what: &QString, id: &QString);

        #[qinvokable]
        fn unstar(self: Pin<&mut KlangApp>, what: &QString, id: &QString);

        /// 1 to 5 stars; 0 takes them back.
        #[qinvokable]
        fn rate(self: Pin<&mut KlangApp>, what: &QString, id: &QString, stars: i32);
    }

    // Asked for on the session bus, e.g. from Plasma's media controls.
    extern "RustQt" {
        /// The window should come to the front; `show` "window" for the big one, "mini" for
        /// a click on the panel's symbol.
        #[qsignal]
        #[cxx_name = "raiseAsked"]
        fn raise_asked(self: Pin<&mut KlangApp>, show: QString);

        #[qsignal]
        #[cxx_name = "quitAsked"]
        fn quit_asked(self: Pin<&mut KlangApp>);
    }

    // Planning a list to a length.
    extern "RustQt" {
        /// Catalog songs laid along an energy arc so that their lengths add up to `seconds`:
        /// JSON array of `{id, at, len, cut}`. `arc` is a JSON array of wanted energies 0..1,
        /// evenly spaced over the span. Play it with `playList(ids, fade, "stop")`.
        #[qinvokable]
        #[cxx_name = "fillPlan"]
        fn fill_plan(self: Pin<&mut KlangApp>, seconds: f64, arc: &QString) -> QString;
    }

    // Playback and choosing, apart from loading (one block per concern).
    extern "RustQt" {
        /// Plays a song now, cut.
        #[qinvokable]
        fn play(self: Pin<&mut KlangApp>, id: &QString);

        /// A radio that stays near an album (`what` "album") or an artist ("artist"): the
        /// first song of the album, or of the artist's first album, plays now; the songs
        /// after it sound like the songs of that album or artist, in turn. Returns the id of
        /// the load (`loaded`, kind "radio"). Without AudioMuse-AI the songs after are random.
        #[qinvokable]
        fn radio(self: Pin<&mut KlangApp>, what: &QString, id: &QString) -> i32;

        /// Plays the songs of `ids` (a JSON array) in order, the first faded in over `fade`
        /// seconds (0 cuts), then `after`: "next" songs that sound alike, "stop" nothing (the
        /// last song plays to its end). An empty array stops.
        #[qinvokable]
        #[cxx_name = "playList"]
        fn play_list(self: Pin<&mut KlangApp>, ids: &QString, fade: f64, after: &QString);

        /// What follows the song playing now: the songs of `ids` (a JSON array) in order,
        /// then songs that sound alike. The song playing now goes on undisturbed.
        #[qinvokable]
        #[cxx_name = "queueList"]
        fn queue_list(self: Pin<&mut KlangApp>, ids: &QString);

        /// Plays one song faded in over `fade` seconds; what follows sounds like it.
        #[qinvokable]
        #[cxx_name = "fadeTo"]
        fn fade_to(self: Pin<&mut KlangApp>, id: &QString, fade: f64);

        /// A mode's own scene: `parts` a JSON array of {id, gain 0..1, start seconds,
        /// once, place {x, y, z} metres (+y ahead, +x right), strip {bass, mid, high dB,
        /// highpass, lowpass Hz}}; all but `id` optional (a looping, flat voice at full
        /// level), each song once. Parts sounding keep playing and move; a part played
        /// once stays over while it is listed.
        #[qinvokable]
        fn scene(self: Pin<&mut KlangApp>, parts: &QString, fade: f64);

        /// Ends a mode's scene: its voices give way to the queue's song, where that waits.
        #[qinvokable]
        #[cxx_name = "toQueue"]
        fn to_queue(self: Pin<&mut KlangApp>, fade: f64);

        /// The sleep timer: `kind` "off", "after" (`minutes` of music, then a fade and a
        /// pause) or "song" (a pause at the end of the song playing). Shown in `status.sleep`.
        #[qinvokable]
        fn sleep(self: Pin<&mut KlangApp>, kind: &QString, minutes: f64);

        /// Puts the songs after the "next" block in random order.
        #[qinvokable]
        fn shuffle(self: Pin<&mut KlangApp>);

        /// `mode` "off", "one" (the song plays again) or "all" (the queue starts over after
        /// its last song). Shown in `status.repeat`.
        #[qinvokable]
        fn repeat(self: Pin<&mut KlangApp>, mode: &QString);

        #[qinvokable]
        fn pause(self: Pin<&mut KlangApp>);
        /// Ends the pause; a queue that waits goes on.
        #[qinvokable]
        fn resume(self: Pin<&mut KlangApp>);
        #[qinvokable]
        fn stop(self: Pin<&mut KlangApp>);
        #[qinvokable]
        fn seek(self: Pin<&mut KlangApp>, seconds: f64);
    }

    // The queue: entries are named by their `key` in the property `queue`.
    extern "RustQt" {
        /// The songs of `ids` (a JSON array) are the new queue, played from the one at index
        /// `at`, also out of a pause; `after` as in `playList`. For what the person puts on:
        /// left before its end it goes to `begun`.
        #[qinvokable]
        #[cxx_name = "playFrom"]
        fn play_from(self: Pin<&mut KlangApp>, ids: &QString, at: i32, after: &QString);

        /// The queue of `begun` with this id plays on from its place, also out of a pause.
        #[qinvokable]
        #[cxx_name = "takeUp"]
        fn take_up(self: Pin<&mut KlangApp>, id: i32);

        /// The queue the last `playFrom` replaced plays again; see `status.undo`.
        #[qinvokable]
        fn undo(self: Pin<&mut KlangApp>);

        /// Takes this one out of `begun`.
        #[qinvokable]
        fn forget(self: Pin<&mut KlangApp>, id: i32);

        /// Plays this entry, also out of a pause.
        #[qinvokable]
        fn jump(self: Pin<&mut KlangApp>, key: i32);

        /// The next song, also out of a pause.
        #[qinvokable]
        fn skip(self: Pin<&mut KlangApp>);

        /// The song before; more than three seconds into a song, its start.
        #[qinvokable]
        fn back(self: Pin<&mut KlangApp>);

        /// Adds the songs of `ids` (a JSON array): `spot` "next" or "end".
        #[qinvokable]
        #[cxx_name = "queueAdd"]
        fn queue_add(self: Pin<&mut KlangApp>, ids: &QString, spot: &QString);

        /// Puts an entry in front of the entry `before`; below 0: at the end.
        #[qinvokable]
        #[cxx_name = "queueMove"]
        fn queue_move(self: Pin<&mut KlangApp>, key: i32, before: i32);

        /// Takes an entry out; the one playing stays.
        #[qinvokable]
        #[cxx_name = "queueRemove"]
        fn queue_remove(self: Pin<&mut KlangApp>, key: i32);

        /// Takes out everything still to come.
        #[qinvokable]
        #[cxx_name = "queueClear"]
        fn queue_clear(self: Pin<&mut KlangApp>);
    }

    // Finding songs in the catalog by sound.
    extern "RustQt" {
        /// The catalog song nearest to a point, not in `skip` (JSON array of ids); "" if none.
        #[qinvokable]
        fn nearest(self: Pin<&mut KlangApp>, valence: f64, energy: f64, skip: &QString) -> QString;

        /// The `count` catalog songs nearest to a point, as a JSON array of `{id, dist}`, nearest
        /// first; `skip` likewise. `bpm` above 0 makes songs near that tempo nearer.
        #[qinvokable]
        #[cxx_name = "nearestMany"]
        fn nearest_many(
            self: Pin<&mut KlangApp>,
            valence: f64,
            energy: f64,
            bpm: f64,
            count: i32,
            skip: &QString,
        ) -> QString;

        /// The catalog song nearest in tempo (half and double time count), not in `skip`.
        #[qinvokable]
        #[cxx_name = "byTempo"]
        fn by_tempo(self: Pin<&mut KlangApp>, bpm: f64, skip: &QString) -> QString;

        /// Stepping stones from one catalog song to another, as a JSON array of ids.
        #[qinvokable]
        #[cxx_name = "bridgePath"]
        fn bridge_path(
            self: Pin<&mut KlangApp>,
            from: &QString,
            to: &QString,
            steps: i32,
        ) -> QString;

        /// Whether the window is the active one; no notice for a new song while it is.
        #[qinvokable]
        #[cxx_name = "setWindowActive"]
        fn set_window_active(self: Pin<&mut KlangApp>, active: bool);

        /// Changes one setting (`key` like "output.volume", "mix.mode") and saves the file.
        #[qinvokable]
        #[cxx_name = "setSetting"]
        fn set_setting(self: Pin<&mut KlangApp>, key: &QString, value: &QString);
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use klang_wire::{
    After, Change, Command, Play, Query, Repeat, Reply, SleepKind, Transport, What, Window,
};

use crate::link::Link;

mod loads;
mod marks;
mod queue;
mod sounds;
mod updates;
mod wired;

pub(crate) use wired::{Meeting, meet};

/// What was heard and added lately before it is loaded.
const NO_LATELY: &str = r#"{"heard":[],"added":[]}"#;
/// No words loaded yet.
const NO_LYRICS: &str = r#"{"id":"","lines":[]}"#;
/// No notes on an album loaded yet.
const NO_NOTES: &str = r#"{"id":"","notes":""}"#;
/// No waveform loaded yet.
const NO_WAVE: &str = r#"{"id":"","points":[]}"#;
/// The queue before the player is open.
const NO_QUEUE: &str = r#"{"playing":null,"waits":null,"entries":[]}"#;

pub struct KlangAppRust {
    status: QString,
    queue: QString,
    begun: QString,
    level: f64,
    low: f64,
    mid: f64,
    high: f64,
    beats: i32,
    spectrum: QString,
    catalog: QString,
    shelf: QString,
    history: QString,
    described: QString,
    found: QString,
    albums: QString,
    artist: QString,
    genres: QString,
    playlists: QString,
    playlist: QString,
    picks: QString,
    lately: QString,
    later: QString,
    later_ids: QString,
    unheard: QString,
    lyrics: QString,
    wave: QString,
    album_notes: QString,
    marks: QString,
    trouble: QString,
    ready: bool,
    muse: bool,
    demo_build: bool,
    settings: QString,
    connection: QString,
    link: Link,
}

impl Default for KlangAppRust {
    fn default() -> Self {
        let mut link = wired::open();
        let settings = wired::settings(&mut link);
        Self {
            status: QString::from("{}"),
            queue: QString::from(NO_QUEUE),
            begun: QString::from("[]"),
            level: 0.0,
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            beats: 0,
            spectrum: QString::from("[]"),
            catalog: QString::from("[]"),
            shelf: QString::from("[]"),
            history: QString::from("[]"),
            described: QString::from("[]"),
            found: QString::from(r#"{"songs":[],"albums":[],"artists":[]}"#),
            albums: QString::from("[]"),
            artist: QString::from(r#"{"albums":[],"similar":[],"top":[]}"#),
            genres: QString::from("[]"),
            playlists: QString::from("[]"),
            playlist: QString::from(r#"{"songs":[]}"#),
            picks: QString::from("[]"),
            lately: QString::from(NO_LATELY),
            later: QString::from("[]"),
            later_ids: QString::from("[]"),
            unheard: QString::from("[]"),
            lyrics: QString::from(NO_LYRICS),
            wave: QString::from(NO_WAVE),
            album_notes: QString::from(NO_NOTES),
            marks: QString::from("{}"),
            trouble: QString::default(),
            ready: false,
            muse: false,
            demo_build: cfg!(feature = "demo"),
            settings: QString::from(&settings),
            connection: QString::from("{}"),
            link,
        }
    }
}

fn s(text: &QString) -> String {
    text.to_string()
}

/// A JSON array from QML; empty if it is none.
fn list(json: &QString) -> Vec<String> {
    serde_json::from_str(&s(json)).unwrap_or_default()
}

impl qobject::KlangApp {
    fn link(self: Pin<&mut Self>) -> &mut Link {
        &mut self.rust_mut().get_mut().link
    }

    fn tell(self: Pin<&mut Self>, command: Command) {
        self.link().send(command);
    }

    /// The text of the reply; `none` if no reply comes.
    fn ask(self: Pin<&mut Self>, query: Query, none: &str) -> QString {
        match self.link().ask(query) {
            Some(Reply::Text(text)) => QString::from(&text),
            Some(Reply::Json(json)) => QString::from(json.text()),
            _ => QString::from(none),
        }
    }

    fn start(mut self: Pin<&mut Self>) {
        self.as_mut().set_trouble(QString::default());
        self.tell(Command::Start);
    }

    fn raised(self: Pin<&mut Self>) {
        self.link().raised();
    }

    fn quit(self: Pin<&mut Self>) {
        self.tell(Command::Quit);
    }

    fn reconnect(mut self: Pin<&mut Self>) {
        self.as_mut().set_trouble(QString::default());
        self.tell(Command::Reconnect);
    }

    fn connect_haptik(self: Pin<&mut Self>) {
        self.tell(Command::ConnectHaptik);
    }

    fn cover(self: Pin<&mut Self>, id: &QString, size: i32) -> QString {
        QString::from(&self.link().cover(&s(id), size))
    }

    fn play(self: Pin<&mut Self>, id: &QString) {
        self.tell(Command::Play(Play::List {
            ids: vec![s(id)],
            fade: 0.0,
            after: After::Next,
        }));
    }

    fn radio(self: Pin<&mut Self>, what: &QString, id: &QString) -> i32 {
        let what = What::parse(&s(what));
        self.id_of(klang_wire::Load::Radio { what, id: s(id) })
    }

    fn play_list(self: Pin<&mut Self>, ids: &QString, fade: f64, after: &QString) {
        self.tell(Command::Play(Play::List {
            ids: list(ids),
            fade,
            after: After::parse(&s(after)),
        }));
    }

    fn queue_list(self: Pin<&mut Self>, ids: &QString) {
        self.tell(Command::Play(Play::Follow { ids: list(ids) }));
    }

    fn play_from(self: Pin<&mut Self>, ids: &QString, at: i32, after: &QString) {
        self.tell(Command::Play(Play::From {
            ids: list(ids),
            at: at.max(0) as usize,
            after: After::parse(&s(after)),
        }));
    }

    fn take_up(self: Pin<&mut Self>, id: i32) {
        self.tell(Command::Transport(Transport::TakeUp { id: id as u32 }));
    }

    fn undo(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Undo));
    }

    fn forget(self: Pin<&mut Self>, id: i32) {
        self.tell(Command::Transport(Transport::Forget { id: id as u32 }));
    }

    fn jump(self: Pin<&mut Self>, key: i32) {
        self.tell(Command::Transport(Transport::Jump { key: key as u32 }));
    }

    fn skip(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Skip));
    }

    fn back(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Back));
    }

    fn fade_to(self: Pin<&mut Self>, id: &QString, fade: f64) {
        self.tell(Command::Play(Play::FadeTo { id: s(id), fade }));
    }

    fn scene(self: Pin<&mut Self>, parts: &QString, fade: f64) {
        self.tell(Command::Play(Play::Scene {
            parts: serde_json::from_str(&s(parts)).unwrap_or_default(),
            fade,
        }));
    }

    fn to_queue(self: Pin<&mut Self>, fade: f64) {
        self.tell(Command::Play(Play::ToQueue { fade }));
    }

    fn sleep(self: Pin<&mut Self>, kind: &QString, minutes: f64) {
        let kind = SleepKind::parse(&s(kind));
        self.tell(Command::Play(Play::Sleep { kind, minutes }));
    }

    fn shuffle(self: Pin<&mut Self>) {
        self.tell(Command::Queue(Change::Shuffle));
    }

    fn repeat(self: Pin<&mut Self>, mode: &QString) {
        self.tell(Command::Queue(Change::Repeat(Repeat::parse(&s(mode)))));
    }

    fn pause(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Pause));
    }

    fn resume(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Resume));
    }

    fn stop(self: Pin<&mut Self>) {
        self.tell(Command::Transport(Transport::Stop));
    }

    fn seek(self: Pin<&mut Self>, seconds: f64) {
        self.tell(Command::Transport(Transport::Seek { seconds }));
    }

    fn set_window_active(self: Pin<&mut Self>, active: bool) {
        self.tell(Command::SetWindow(match active {
            true => Window::Active,
            false => Window::Inactive,
        }));
    }

    fn set_window_mini(self: Pin<&mut Self>) {
        self.tell(Command::SetWindow(Window::Mini));
    }

    fn set_setting(mut self: Pin<&mut Self>, key: &QString, value: &QString) {
        if let Some(Reply::Json(json)) = self.as_mut().link().set_setting(s(key), s(value)) {
            self.set_settings(QString::from(json.text()));
        }
    }
}
