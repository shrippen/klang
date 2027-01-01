import QtQuick

// A stand-in for KlangApp, as far as the modes read it. A load command returns an id.
// Outside the `test-only` blocks it must match app.rs (names, inputs, types); the Rust test
// `fakeapp_test` checks that. `end` finishes a load with the `loaded` report. A test sets the
// data property (`shelf`, …) and, for a failed load, `trouble` before `end`. No `busy` or
// `failed`: KlangApp has neither, so a mode still reading them fails here as in the app.
QtObject {
    id: app

    property bool ready: true
    property bool muse: true
    property bool demoBuild: false
    property string trouble: ""
    property string connection: "{}"
    property string status: "{}"
    property string queue: '{"playing":null,"waits":null,"entries":[]}'
    property string begun: "[]"
    property string settings: "{}"
    // "" is Qt's own place.
    property url memoryFile
    property string shelf: "[]"
    property string catalog: "[]"
    property string history: "{}"
    property string described: "[]"
    property string found: '{"songs":[],"albums":[],"artists":[]}'
    property string way: '{"songs":[],"same":false}'
    property string albums: "[]"
    property string genres: "[]"
    property string outputs: "[]"
    property string artist: '{"albums":[],"similar":[],"top":[]}'
    property string playlists: "[]"
    property string playlist: '{"songs":[]}'
    property string suggestions: '{"id":"","songs":[]}'
    property string rules: "{}"
    property string picks: "[]"
    property string lately: '{"heard":[],"added":[]}'
    property string later: "[]"
    property string laterIds: "[]"
    property string unheard: "[]"
    property string heard: '{"first":null,"before":null,"songCount":0,"songs":[],"artists":[],"hours":[]}'
    property string onDay: '{"days":[],"partial":false}'
    property string diary: '{"days":[],"missing":null}'
    property string lyrics: '{"id":"","lines":[]}'
    property string wave: '{"id":"","points":[]}'
    property string waveFine: '{"id":"","rate":0,"low":"","mid":"","high":""}'
    property string grid: '{"id":"","bpm":0,"bars":[],"loudness":[]}'
    property string albumNotes: '{"id":"","notes":""}'
    property string stations: "[]"
    property string radios: "[]"
    property string places: "[]"
    property string placeHits: '{"text":"","places":[],"stations":[]}'
    property string headphones: '{"text":"","hits":[]}'
    property string kept: "[]"
    property string place: '{"id":"","stations":[]}'
    property string marks: "{}"
    property string spectrum: "[]"
    property string samples: '{"rate":0,"samples":[]}'
    property real level: 0
    property real low: 0
    property real mid: 0
    property real high: 0
    property real headYaw: 0
    property int beats: 0

    signal loaded(int id, string kind, string outcome, string reason)
    signal coverReady(string id, int size, string url)
    signal raiseAsked(string show, string at)
    signal quitAsked()

    // test-only begin
    // What the next profile file read says.
    property var profile: ({ error: "read" })
    // Ids of songs a page does not know, put in front of every nearest-song answer: the
    // player's catalog may hold songs a page left out.
    property var foreign: []
    // Every command the mode sent: {kind, args}.
    property var calls: []
    // What the service does of a `setSound` before it answers: (device, changes).
    property var serve: null
    // The id each kind of load was last given.
    property var pending: ({})
    property int lastId: 0

    // Displays that asked for `samples` and have not let go.
    property int watchers: 0

    function record(kind, args) {
        calls = calls.concat([{ kind: kind, args: args }])
    }

    function begin(kind, args) {
        lastId++
        pending[kind] = lastId
        record(kind, args)
        return lastId
    }

    function count(kind) {
        return calls.filter(function (c) { return c.kind === kind }).length
    }

    // Finishes the load of `kind` the way the player does: reports it once.
    function end(kind, outcome, reason) {
        loaded(pending[kind], kind, outcome, reason || "")
    }

    // A stand-in for klang-dsp's curve: each band a bell of its gain around its frequency.
    function fakeCurve(eq, hz) {
        return hz.map(function (f) {
            return (eq.enabled ? eq.bands : []).reduce(function (db, b) {
                var octaves = Math.log(f / b.hz) / Math.LN2
                return db + b["gain-db"] / (1 + Math.pow(octaves * b.q * 2, 2))
            }, 0)
        })
    }

    // The catalog's ids not in `skip` (a JSON list): the answer of the player's nearest-song
    // lookups, whose real maths the modes do not test here.
    function unskipped(skip) {
        var left = JSON.parse(skip || "[]")
        return JSON.parse(catalog).map(function (s) { return s.id }).filter(function (id) { return left.indexOf(id) < 0 })
    }
    // test-only end

    function loadShelf(order, n) { return begin("shelf", [order, n]) }
    function loadCatalog(n) { return begin("catalog", [n]) }
    function loadCatalogWith(n, id) { return begin("catalog", [n, id]) }
    function loadSounds(ids) { return begin("catalog", [ids]) }
    function loadAlbum(id) { return begin("album", [id]) }
    function loadAlbumNotes(id) { return begin("albumNotes", [id]) }
    function loadHistory(years) { return begin("history", [years]) }
    function loadHeard(from, to, named) { return begin("heard", [from, to, named]) }
    function loadOnDay(spans, named) { return begin("onDay", [spans, named]) }
    function loadDiary(spans) { return begin("diary", [spans]) }
    function describe(text, n) { return begin("describe", [text, n]) }

    function find(text, n) { return begin("find", [text, n]) }
    function loadAlbums(order, n, offset) { return begin("albums", [order, n, offset]) }
    function loadGenres() { return begin("genres", []) }
    function loadOutputs() { return begin("outputs", []) }
    function eqFile(path) {
        record("eqFile", [path])
        return JSON.stringify(profile)
    }
    function eqCurve(eq, hz) { return JSON.stringify(fakeCurve(JSON.parse(eq), JSON.parse(hz))) }
    function loadArtist(id) { return begin("artist", [id]) }
    function loadWay(fromWhat, from, toWhat, to, count, by) { return begin("way", [fromWhat, from, toWhat, to, count, by]) }
    function loadLately(n) { return begin("lately", [n]) }
    function loadUnheard(n) { return begin("unheard", [n]) }
    function loadLyrics(id) { return begin("lyrics", [id]) }
    function loadWave(id) { return begin("wave", [id]) }
    function loadWaveFine(id) { return begin("waveFine", [id]) }
    function loadGrid(id) { return begin("grid", [id]) }
    function loadStations() { return begin("stations", []) }
    function tune(id) { return begin("tune", [id]) }
    function loadRadios() { return begin("radios", []) }
    function tuneLive(id) { return begin("tuneLive", [id]) }
    function loadPlaces() { return begin("places", []) }
    function findPlaces(text) { return begin("findPlaces", [text]) }
    function loadPlace(id) { return begin("place", [id]) }
    function tuneStation(id) { return begin("tuneStation", [id]) }
    function findHeadphones(text) { return begin("findHeadphones", [text]) }
    function loadKept() { return begin("kept", []) }
    function keepStation(id) { record("keepStation", [id]) }
    function dropStation(id) { record("dropStation", [id]) }
    function orderRadios(ids) { record("orderRadios", [ids]) }
    function orderKept(ids) { record("orderKept", [ids]) }
    function leaveLive() { record("leaveLive", []) }
    function loadPlaylists() { return begin("playlists", []) }
    function loadPlaylist(id) { return begin("playlist", [id]) }
    function smoothPlaylist(id) { return begin("smooth", [id]) }
    function loadSuggestions(id) { return begin("suggestions", [id]) }
    function loadRules(id) { return begin("rules", [id]) }
    function saveRules(id, name, rules) { begin("toPlaylist", [id, name, rules]); record("saveRules", [id, name, rules]); return lastId }
    function addToPlaylist(id, ids) { begin("toPlaylist", [id, ids]); record("addToPlaylist", [id, ids]); return lastId }
    function newPlaylist(name, ids) { begin("toPlaylist", [name, ids]); record("newPlaylist", [name, ids]); return lastId }
    function renamePlaylist(id, name) { begin("toPlaylist", [id, name]); record("renamePlaylist", [id, name]); return lastId }
    function deletePlaylist(id) { begin("toPlaylist", [id]); record("deletePlaylist", [id]); return lastId }
    function removeFromPlaylist(id, index, song) { begin("toPlaylist", [id, index, song]); record("removeFromPlaylist", [id, index, song]); return lastId }
    function movePlaylistSong(id, from, to, song) { begin("toPlaylist", [id, from, to, song]); record("movePlaylistSong", [id, from, to, song]); return lastId }
    function loadPicks() { return begin("picks", []) }
    function loadLater() { return begin("later", []) }
    function noteLater(id) { record("noteLater", [id]) }
    function unnoteLater(id) { record("unnoteLater", [id]) }

    function star(what, id) { record("star", [what, id]) }
    function unstar(what, id) { record("unstar", [what, id]) }
    function rate(what, id, stars) { record("rate", [what, id, stars]) }

    function cover(id, size) { record("cover", [id, size]); return "" }

    function nearest(valence, energy, skip) { return unskipped(skip)[0] || "" }
    function byTempo(bpm, skip) { return unskipped(skip)[0] || "" }
    function nearestMany(valence, energy, bpm, n, skip) {
        return JSON.stringify(foreign.concat(unskipped(skip)).slice(0, n).map(function (id, k) { return { id: id, dist: k / 10 } }))
    }

    // The catalog in order, each song once, the last cut to `seconds`: the player's real
    // picking is tested in Rust.
    function fillPlan(seconds, arc) {
        var plan = []
        var at = 0
        JSON.parse(catalog).forEach(function (s) {
            if (at >= seconds) {
                return
            }
            var len = Math.min(s.duration, seconds - at)
            plan.push({ id: s.id, at: at, len: len, cut: len < s.duration })
            at += len
        })
        return JSON.stringify(plan)
    }

    function setWindowMini() { record("setWindowMini", []) }
    function setFullScreen(open) { record("setFullScreen", [open]) }
    function watchSamples() { watchers++; record("watchSamples", []) }
    function unwatchSamples() { watchers--; record("unwatchSamples", []) }
    function playList(ids, fade, after) { record("playList", [ids]) }
    function queueList(ids) { record("queueList", [ids]) }
    function playFrom(ids, at, after, guests) { record("playFrom", [ids, at, after, guests]) }
    function takeUp(id) { record("takeUp", [id]) }
    function forget(id) { record("forget", [id]) }
    function jump(key) { record("jump", [key]) }
    function skip() { record("skip", []) }
    function back() { record("back", []) }
    function queueAdd(ids, spot) { record("queueAdd", [ids, spot]) }
    function queueMove(key, before) { record("queueMove", [key, before]) }
    function queueRemove(key) { record("queueRemove", [key]) }
    function queueClear() { record("queueClear", []) }
    function radio(what, id) { record("radio", [what, id]); return 0 }
    function play(id) { record("play", [id]) }
    function scene(parts, fade) { record("scene", [parts, fade]) }
    function toQueue(fade) { record("toQueue", [fade]) }
    function ambience(mode, fade) { record("ambience", [mode, fade]) }
    function fadeTo(id, fade) { record("fadeTo", [id, fade]) }
    function seek(seconds) { record("seek", [seconds]) }
    function sleep(kind, minutes) { record("sleep", [kind, minutes]) }
    function setTempo(percent) { record("setTempo", [percent]) }
    function shuffle() { record("shuffle", []) }
    function repeat(mode) { record("repeat", [mode]) }
    function undo() { record("undo", []) }
    function pause() { record("pause", []) }
    function resume() { record("resume", []) }
    function stop() { record("stop", []) }
    function reopenOutput() { record("reopenOutput", []) }
    function setSetting(key, value) { record("setSetting", [key, value]) }
    function setSound(device, changes) {
        record("setSound", [device, changes])
        if (serve) {
            serve(device, changes)
        }
    }
    function setWindowActive(active) { record("setWindowActive", [active]) }
    function start() { record("start", []) }
    function reconnect() { record("reconnect", []) }
    function dropHistory(id) { record("dropHistory", [id]) }
    function raised() { record("raised", []) }
    function quit() { record("quit", []) }
    function connectHaptik() {}
    function headWish(wish) { record("headWish", [wish]) }
    function poll() {}
    property string presets: "{}"
    function fetchPresets() { record("fetchPresets", []) }
    function stopPresets() { record("stopPresets", []) }
    function bridgePath(from, to, steps) { return "[]" }
}
