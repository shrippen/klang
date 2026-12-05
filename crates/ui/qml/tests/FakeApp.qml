import QtQuick

// A stand-in for KlangApp, as far as the modes read it. A load command returns an id and,
// like the old core, sets `busy`. `opens: false` plays a player that never opens: the load
// never ends, so `busy` never goes back to empty (the old core set it and left it).
// `end` finishes a load the way the player does: failure flag and reason, `busy` back to
// empty, and the `loaded` report. A test sets the data property (`shelf`, …) before `end`.
QtObject {
    id: app

    property bool ready: true
    property bool muse: true
    property bool opens: true
    property string busy: ""
    property string failed: ""
    property string trouble: ""
    // When set, `trouble` holds this other message when a load ends (only for relapse guards:
    // the old core set the load's reason right before `busy` went empty).
    property string laterTrouble: ""
    property string status: "{}"
    property string settings: "{}"
    property string shelf: "[]"
    property string catalog: "[]"
    property string history: "[]"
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
        failed = ""
        busy = kind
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
            failed = outcome === "failed" ? kind : ""
            busy = ""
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
    function nearestMany(valence, energy, n, skip) { return JSON.stringify(unskipped(skip).slice(0, n)) }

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
