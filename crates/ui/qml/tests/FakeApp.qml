import QtQuick

// A stand-in for KlangApp, as far as the modes read it. A load command returns an id and,
// like the old core, sets `busy` (only when `opens`: a player that never opens sets nothing).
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
    // When set, a later message overwrites `trouble` before the old modes read it.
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
        if (opens) {
            failed = ""
            busy = kind
        }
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

    function playList(ids, fade, when) { record("playList", [ids]) }
    function queueList(ids) { record("queueList", [ids]) }
    function play(id) { record("play", [id]) }
    function scene(json, glide) {}
    function pause() {}
    function resume() {}
    function stop() {}
    function setSetting(key, json) {}
    function bridgePath(a, b) { return "" }
}
