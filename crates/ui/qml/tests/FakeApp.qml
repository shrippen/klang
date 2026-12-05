import QtQuick

// A stand-in for KlangApp, as far as the modes read it. A load command returns an id.
// `opens: false` plays a player that never opens: `end` then only reports, `trouble` stays.
// `end` finishes a load the way the player does: the reason in `trouble` and the `loaded`
// report. A test sets the data property (`shelf`, …) before `end`. No `busy` or `failed`:
// KlangApp has neither, so a mode still reading them fails here as in the app.
QtObject {
    id: app

    property bool ready: true
    property bool muse: true
    property bool opens: true
    property string trouble: ""
    // When set, `trouble` holds this other message when a load ends (only for relapse guards:
    // the old core set the load's reason right before its shared load flag cleared).
    property string laterTrouble: ""
    property string status: "{}"
    property string settings: "{}"
    property string shelf: "[]"
    property string catalog: "[]"
    property string history: "[]"
    // Ids of songs a page does not know, put in front of every nearest-song answer: the
    // player's catalog may hold songs a page left out.
    property var foreign: []
    property string described: "[]"
    property string spectrum: "[]"
    property real level: 0
    property real low: 0
    property real mid: 0
    property real high: 0
    property real beat: 0
    property real beats: 0
    // Every command the mode sent: {kind, args}.
    property var calls: []
    // The id each kind of load was last given.
    property var pending: ({})
    property int lastId: 0

    signal loaded(int id, string kind, string outcome, string reason)

    function record(kind, args) {
        calls = calls.concat([{ kind: kind, args: args }])
    }

    function start(kind, args) {
        lastId++
        pending[kind] = lastId
        record(kind, args)
        return lastId
    }

    function count(kind) {
        return calls.filter(function (c) { return c.kind === kind }).length
    }

    function loadShelf(order, n) { return start("shelf", [order, n]) }
    function loadCatalog(n) { return start("catalog", [n]) }
    function loadSounds(ids) { return start("catalog", [ids]) }
    function loadAlbum(id) { return start("album", [id]) }
    function loadHistory() { return start("history", []) }
    function describe(text, n) { return start("describe", [text, n]) }

    function end(kind, outcome, reason) {
        var id = pending[kind]
        var why = reason || ""
        if (opens) {
            trouble = laterTrouble !== "" ? laterTrouble : why
        }
        loaded(id, kind, outcome, why)
    }

    // The catalog's ids not in `skip` (a JSON list): the answer of the player's nearest-song
    // lookups, whose real maths the modes do not test here.
    function unskipped(skip) {
        var left = JSON.parse(skip || "[]")
        return JSON.parse(catalog).map(function (s) { return s.id }).filter(function (id) { return left.indexOf(id) < 0 })
    }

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

    function playList(ids, fade, when) { record("playList", [ids]) }
    function queueList(ids) { record("queueList", [ids]) }
    function play(id) { record("play", [id]) }
    function scene(json, glide) {}
    function fadeTo(id, gain, seconds) {}
    function seek(id, seconds) {}
    function pause() {}
    function resume() {}
    function stop() {}
    function setSetting(key, json) {}
    function bridgePath(a, b) { return "[]" }
}
