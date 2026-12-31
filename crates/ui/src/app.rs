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
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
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
        /// The samples heard last: {rate, samples: [l, r, l, r, ...]}, -32767..32767 being
        /// full scale; empty without a `watchSamples`.
        #[qproperty(QString, samples)]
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
        /// The way of the last `loadWay`: {songs, same}; `songs` as in the catalog, the first and
        /// last the two ends, none if there is no way; `same`: both ends are one song.
        #[qproperty(QString, way)]
        /// The last page of `loadAlbums`: albums as in `shelf`, their `songs` empty.
        #[qproperty(QString, albums)]
        /// The genres of the last `loadGenres`: [{name, albums}], `albums` their album count.
        #[qproperty(QString, genres)]
        /// The sound cards of the last `loadOutputs`: [{id, name, isDefault, channels}].
        #[qproperty(QString, outputs)]
        /// The artist of the last `loadArtist`: {id, name, count, cover, albums, bio,
        /// similar: [{id, name, cover}], top: [song]}.
        #[qproperty(QString, artist)]
        /// The playlists of the last `loadPlaylists`: [{id, name, comment, owner, count,
        /// duration, cover, readonly}].
        #[qproperty(QString, playlists)]
        /// The playlist of the last `loadPlaylist`: as above, plus `songs` as in `catalog`.
        #[qproperty(QString, playlist)]
        /// What would fit a playlist, of the last `loadSuggestions`: {id, songs}.
        #[qproperty(QString, suggestions)]
        /// What the last `loadRules` brought: {id, name, editable, bpm, plain, rules}.
        #[qproperty(QString, rules)]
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
        /// What the last `loadHeard` brought: {from, to, first, before, songCount, songs:
        /// [{id, title, artist, albumId, album, cover, duration, plays, seconds}],
        /// artists: [{id, name, plays, seconds}], albums: [{id, name, artist, cover, plays,
        /// seconds}], hours: [{at, seconds}]}; times are Unix seconds, `hours` the hours that
        /// had music.
        #[qproperty(QString, heard)]
        /// What the last `loadOnDay` brought: one entry as `heard` per span with an album.
        #[qproperty(QString, on_day, cxx_name = "onDay")]
        /// What the last `loadDiary` brought: {days: [{from, runs: [{kind, songs}]}],
        /// missing: null or {why, detail}}; `songs` as in the catalog, each with `at`.
        #[qproperty(QString, diary)]
        /// The words of the last `loadLyrics`: {id, lines: [{at, text}]}; `id` is the song's,
        /// `at` the second a line is sung at, null in a text without times.
        #[qproperty(QString, lyrics)]
        /// The loudness of the last `loadWave`: {id, points: [0..1]}; `id` is the song's.
        #[qproperty(QString, wave)]
        /// The last `loadWaveFine`: {id, rate, low, mid, high}, see `views::fine_wave`.
        #[qproperty(QString, wave_fine, cxx_name = "waveFine")]
        /// The bars of the last `loadGrid`: {id, bpm, bars: [seconds], loudness: [0..1]};
        /// no bars without a grid worth trusting.
        #[qproperty(QString, grid)]
        /// The notes of the last `loadAlbumNotes`: {id, notes}; `id` is the album's.
        #[qproperty(QString, album_notes, cxx_name = "albumNotes")]
        /// The stations there are: [{id, kind: "mix"|"decade"|"mood", songs?}].
        #[qproperty(QString, stations)]
        /// The internet radios of the last `loadRadios`: [{id, name, cover, homePage}].
        #[qproperty(QString, radios)]
        #[qproperty(QString, places)]
        #[qproperty(QString, place)]
        #[qproperty(QString, place_hits, cxx_name = "placeHits")]
        /// What the last `findHeadphones` found: {text, hits: [{id, vendor, model, profiles:
        /// [{author, details, preamp, bands, cut, unknown}]}]}.
        #[qproperty(QString, headphones)]
        /// [{id, kept, also?, name, placeId, place, country, gone}]: the stations kept, in the person's order, else newest first.
        #[qproperty(QString, kept)]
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
        /// The file of the window's `Settings` objects (`memory.rs`).
        #[qproperty(QUrl, memory_file, cxx_name = "memoryFile")]
        /// How each server answered the last connect: {navidrome, audiomuse, player}, each
        /// {state: checking|ok|off|failed, problem, detail}; haptik: {state: failed, problem}.
        #[qproperty(QString, connection)]
        /// The settings every mode shares, as the settings file holds them.
        #[qproperty(QString, settings)]
        /// Fetching the Milkdrop presets: {state: loading|done|stopped|failed, got,
        /// of, folder, why, run}; {} before the first fetch.
        #[qproperty(QString, presets)]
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

        /// Where the head looks now is the front, while it is followed.
        #[qinvokable]
        #[cxx_name = "centreHead"]
        fn centre_head(self: Pin<&mut KlangApp>);

        /// Fetches the Milkdrop preset collection from GitHub; the person has said yes.
        #[qinvokable]
        #[cxx_name = "fetchPresets"]
        fn fetch_presets(self: Pin<&mut KlangApp>);

        #[qinvokable]
        #[cxx_name = "stopPresets"]
        fn stop_presets(self: Pin<&mut KlangApp>);

        /// A display wants `samples`; every call needs its `unwatchSamples`.
        #[qinvokable]
        #[cxx_name = "watchSamples"]
        fn watch_samples(self: Pin<&mut KlangApp>);

        #[qinvokable]
        #[cxx_name = "unwatchSamples"]
        fn unwatch_samples(self: Pin<&mut KlangApp>);

        /// Drains levels, events and finished loads into the properties.
        #[qinvokable]
        fn poll(self: Pin<&mut KlangApp>);

        /// Every load returns an id; when it ends, `loaded` reports it once (see docs/PLAYER.md).
        #[qinvokable]
        #[cxx_name = "loadCatalog"]
        fn load_catalog(self: Pin<&mut KlangApp>, count: i32) -> i32;

        /// The same, with the song `id` (one the app has seen) among them and in their ranks.
        #[qinvokable]
        #[cxx_name = "loadCatalogWith"]
        fn load_catalog_with(self: Pin<&mut KlangApp>, count: i32, id: &QString) -> i32;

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

        /// What was heard from `from` up to `to` (Unix seconds), into `heard`, with
        /// the `named` best songs, artists and albums; `empty` without any listening in that span.
        #[qinvokable]
        #[cxx_name = "loadHeard"]
        fn load_heard(self: Pin<&mut KlangApp>, from: f64, to: f64, named: i32) -> i32;

        /// As `loadHeard` for each span of `spans` ([[from, to]]), into `onDay`; `empty`
        /// without any listening in them.
        #[qinvokable]
        #[cxx_name = "loadOnDay"]
        fn load_on_day(self: Pin<&mut KlangApp>, spans: &QString, named: i32) -> i32;

        /// The history of each of `spans` (JSON `[[from, to]]`, the days, newest first),
        /// into `diary`.
        #[qinvokable]
        #[cxx_name = "loadDiary"]
        fn load_diary(self: Pin<&mut KlangApp>, spans: &QString) -> i32;

        /// Songs for a description, into `described`.
        #[qinvokable]
        fn describe(self: Pin<&mut KlangApp>, text: &QString, count: i32) -> i32;

        /// Songs, albums and artists for what was typed, up to `count` of each, into `found`.
        #[qinvokable]
        fn find(self: Pin<&mut KlangApp>, text: &QString, count: i32) -> i32;

        /// Up to `count` songs from one end to the other into `way`. An end is a `what`
        /// ("song", "album", "artist") and its id; an album or artist stands there with its
        /// most played song.
        #[qinvokable]
        #[cxx_name = "loadWay"]
        fn load_way(
            self: Pin<&mut KlangApp>,
            from_what: &QString,
            from: &QString,
            to_what: &QString,
            to: &QString,
            count: i32,
        ) -> i32;

        /// `count` albums in `order` (as in `loadShelf`, or `artist`, `highest`, `genre:<name>`,
        /// `years:<from>:<to>`, newest first if `from` is the later) from the one at `offset`
        /// on, into `albums`: one request, for lists that grow as they are scrolled.
        #[qinvokable]
        #[cxx_name = "loadAlbums"]
        fn load_albums(self: Pin<&mut KlangApp>, order: &QString, count: i32, offset: i32) -> i32;

        /// The outputs of this computer, into `outputs`; can be slow, needs no server.
        #[qinvokable]
        #[cxx_name = "loadOutputs"]
        fn load_outputs(self: Pin<&mut KlangApp>) -> i32;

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

        /// Plays the playlist `id` with each song leading into the next; only the last
        /// choice of music plays. Kind `smooth`.
        #[qinvokable]
        #[cxx_name = "smoothPlaylist"]
        fn smooth_playlist(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// Songs that would fit the playlist `id`, into `suggestions`.
        #[qinvokable]
        #[cxx_name = "loadSuggestions"]
        fn load_suggestions(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The rules of the smart playlist `id` ("": of one to be made), into `rules`.
        #[qinvokable]
        #[cxx_name = "loadRules"]
        fn load_rules(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// Writes `name` and the `rules` (JSON) to the smart playlist `id`, or makes one for
        /// ""; ends as `addToPlaylist` does.
        #[qinvokable]
        #[cxx_name = "saveRules"]
        fn save_rules(
            self: Pin<&mut KlangApp>,
            id: &QString,
            name: &QString,
            rules: &QString,
        ) -> i32;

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

        /// The waveform in three bands, into `waveFine`: as `loadWave`; `empty` for a song
        /// too long for it.
        #[qinvokable]
        #[cxx_name = "loadWaveFine"]
        fn load_wave_fine(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The bar grid of a song, into `grid`: needs the whole file, as `loadWave` does;
        /// `empty` when there is none worth trusting.
        #[qinvokable]
        #[cxx_name = "loadGrid"]
        fn load_grid(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// A load ended, once per load. `kind`: catalog, shelf, album, history, heard, onDay, describe, find,
        /// albums, genres, artist, playlists, playlist, rules, smooth, suggestions, toPlaylist, picks, lately, later, unheard, lyrics, albumNotes, wave, waveFine, grid, radio, stations, tune, radios, outputs, way, places, place, findPlaces, findHeadphones, kept.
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
        /// a click on the panel's symbol, `at` that click as "x,y", empty if unknown.
        #[qsignal]
        #[cxx_name = "raiseAsked"]
        fn raise_asked(self: Pin<&mut KlangApp>, show: QString, at: QString);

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

        /// The stations with enough songs, into `stations`.
        #[qinvokable]
        #[cxx_name = "loadStations"]
        fn load_stations(self: Pin<&mut KlangApp>) -> i32;

        /// Plays the station `id` (from `stations`) from now on, without end; `status.station`
        /// names it while it plays. Returns the id of the load (`loaded`, kind "tune").
        #[qinvokable]
        fn tune(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The places of the world's internet radios (Radio Browser) into `places`; needs
        /// the setting `radio-browser`, else `failed` with "no-consent".
        #[qinvokable]
        #[cxx_name = "loadPlaces"]
        fn load_places(self: Pin<&mut KlangApp>) -> i32;

        /// The stations of the place `id` into `place`, as `loadPlaces`.
        #[qinvokable]
        #[cxx_name = "loadPlace"]
        fn load_place(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// What of the list holds every word of `text` into `placeHits`, as `loadPlaces`.
        #[qinvokable]
        #[cxx_name = "findPlaces"]
        fn find_places(self: Pin<&mut KlangApp>, text: &QString) -> i32;

        /// The headphones of OPRA that fit `text` into `headphones`; an empty one only loads
        /// the list. Needs the setting `opra`, else `failed` with "no-consent". Kind
        /// `findHeadphones`.
        #[qinvokable]
        #[cxx_name = "findHeadphones"]
        fn find_headphones(self: Pin<&mut KlangApp>, text: &QString) -> i32;

        /// The stations kept into `kept`; without the yes as the file has them.
        #[qinvokable]
        #[cxx_name = "loadKept"]
        fn load_kept(self: Pin<&mut KlangApp>) -> i32;

        /// Keeps the station `id` of the list; `kept` follows.
        #[qinvokable]
        #[cxx_name = "keepStation"]
        fn keep_station(self: Pin<&mut KlangApp>, id: &QString);

        /// Drops a station kept, by its `kept`.
        #[qinvokable]
        #[cxx_name = "dropStation"]
        fn drop_station(self: Pin<&mut KlangApp>, id: &QString);

        /// The person's order of the server's internet radios ([id]); the next
        /// `loadRadios` brings them so.
        #[qinvokable]
        #[cxx_name = "orderRadios"]
        fn order_radios(self: Pin<&mut KlangApp>, ids: &QString);

        /// The same of the stations kept, by their `kept`; `kept` follows.
        #[qinvokable]
        #[cxx_name = "orderKept"]
        fn order_kept(self: Pin<&mut KlangApp>, ids: &QString);

        /// As `tuneLive`, for a station of `place`; `status.onAir` names it (`station`) and
        /// its place (`placeId`).
        #[qinvokable]
        #[cxx_name = "tuneStation"]
        fn tune_station(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// The internet radios the server keeps, into `radios`.
        #[qinvokable]
        #[cxx_name = "loadRadios"]
        fn load_radios(self: Pin<&mut KlangApp>) -> i32;

        /// Plays the internet radio `id` (from `radios`) until other music is asked for; the
        /// queue waits. `status.onAir` is {id, name, cover, homePage, state, title, song, why, held, behind,
        /// marks}; `airWaits`, the same, is the one waiting under a mode
        /// while it is on, `state` "connecting", "playing", "buffering", "retrying", "paused"
        /// or "failed"; else null. There is no song to sleep after then. Returns the id of the
        /// load (`loaded`, kind "tune"; `failed` without a server or for an unknown id).
        #[qinvokable]
        #[cxx_name = "tuneLive"]
        fn tune_live(self: Pin<&mut KlangApp>, id: &QString) -> i32;

        /// Leaves the internet radio: the queue plays on if it played before, else it waits.
        #[qinvokable]
        #[cxx_name = "leaveLive"]
        fn leave_live(self: Pin<&mut KlangApp>);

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

        /// Ends a mode's scene: its voices give way to the queue's song, where that waits, or
        /// to the internet radio under it. Without a scene nothing: a station stays.
        #[qinvokable]
        #[cxx_name = "toQueue"]
        fn to_queue(self: Pin<&mut KlangApp>, fade: f64);

        /// The mode's own sound over `fade` seconds, until something else is asked for; the
        /// queue waits. `status.ambience` names it, `toQueue` ends it.
        #[qinvokable]
        fn ambience(self: Pin<&mut KlangApp>, mode: &QString, fade: f64);

        /// The sleep timer: `kind` "off", "after" (`minutes` of music, then a fade and a
        /// pause) or "song" (a pause at the end of the song playing). Shown in `status.sleep`.
        #[qinvokable]
        fn sleep(self: Pin<&mut KlangApp>, kind: &QString, minutes: f64);

        /// The songs' tempo in percent, at the same pitch; the player takes the nearest step
        /// it offers. `status.tempo` shows it, null where it cannot be changed.
        #[qinvokable]
        #[cxx_name = "setTempo"]
        fn set_tempo(self: Pin<&mut KlangApp>, percent: i32);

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
        /// Opens the chosen output anew, e.g. once it is plugged in again.
        #[qinvokable]
        #[cxx_name = "reopenOutput"]
        fn reopen_output(self: Pin<&mut KlangApp>);
        /// To this second of the song; on a station, this long after the oldest held.
        #[qinvokable]
        fn seek(self: Pin<&mut KlangApp>, seconds: f64);
    }

    // The queue: entries are named by their `key` in the property `queue`.
    extern "RustQt" {
        /// The songs of `ids` (a JSON array) are the new queue, played from the one at index
        /// `at`, also out of a pause; `after` as in `playList`. For what the person puts on:
        /// left before its end it goes to `begun`. `guests`: "welcome" lets the DJ (setting
        /// `dj`) put songs between them, "never" for a mix or a mode that chose them itself.
        #[qinvokable]
        #[cxx_name = "playFrom"]
        fn play_from(
            self: Pin<&mut KlangApp>,
            ids: &QString,
            at: i32,
            after: &QString,
            guests: &QString,
        );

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

        /// The gain in dB the EQ `eq` (JSON as `dsp.eq`) has at each frequency of `hz`
        /// (a JSON array of Hz), as a JSON array; "[]" if either is not that.
        #[qinvokable]
        #[cxx_name = "eqCurve"]
        fn eq_curve(self: Pin<&mut KlangApp>, eq: &QString, hz: &QString) -> QString;

        /// The headphone profile (`ParametricEQ.txt`) in the file at `path`, at once:
        /// {preamp, bands}, or {error, detail}.
        #[qinvokable]
        #[cxx_name = "eqFile"]
        fn eq_file(self: Pin<&mut KlangApp>, path: &QString) -> QString;

        /// Changes one setting (`key` like "output.volume", "mix.mode") and saves the file.
        #[qinvokable]
        #[cxx_name = "setSetting"]
        fn set_setting(self: Pin<&mut KlangApp>, key: &QString, value: &QString);
        #[qinvokable]
        #[cxx_name = "setSound"]
        fn set_sound(self: Pin<&mut KlangApp>, device: &QString, changes: &QString);
    }
}

use call::{list, s};
use state::KlangAppRust;

mod call;
mod eq;
mod loads;
mod marks;
mod queue;
mod samples;
mod shell;
mod sounds;
mod state;
mod transport;
mod updates;
mod wired;

pub(crate) use wired::{Meeting, meet};
