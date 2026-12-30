import QtQuick

// What the person wished to hear against what the player says, in one state:
//
//   ""  ──play──► wanted ──stations──► tuned ──status──► tried ──► playing
//                 (on their way)       (not heard of)      │ not in time: the next station,
//                                                          ▼ once round
//                                                        given ──Enter, Space──► tuned
//
// While wanted or tuned an old status may still name what was before: it says nothing. Anything
// else than what was wished prevails.
Item {
    id: radio

    property var app
    property var status: ({})
    // The places are there.
    property bool ready: false
    // A station that does not play gives way after this long, sooner once it has failed.
    property int stationWaitMs: 8000
    property int failedWaitMs: 1500

    // The yes was taken back while the globe was open.
    property bool revoked: false

    // "", "wanted", "tuned", "tried", "playing" or "given".
    property string wish: ""
    readonly property bool pending: wish === "wanted" || wish === "tuned"

    // The place whose stations were asked for, those held and the one among them.
    property string asked: ""
    property var held: ({ id: "", stations: [] })
    property int index: 0
    readonly property var station: held.stations[index] || null

    // The station of the list that is on, and where.
    readonly property var listed: status.onAir && status.onAir.placeId ? status.onAir : null
    readonly property string listedPlace: listed ? listed.placeId : ""
    readonly property string chosen: asked || listedPlace || held.id

    property int request: 0
    property int tuneRequest: 0
    // The station a search asked for, once its place is there.
    property string wanted: ""
    // Round the place: the direction, and how many are tried.
    property int way: 1
    property int tried: 0
    // What was on as we asked, and what we asked for: an old status may still name it.
    property var past: ({})
    // As last heard: a pause that begins while a place loads holds.
    property bool paused: false

    function open(id, toPlay) {
        stop()
        wish = toPlay ? "wanted" : ""
        wanted = ""
        asked = id
        if (toPlay) {
            passed(sounds())
        }
        request = app.loadPlace(id)
    }

    // Plays the place, unless it plays already.
    function play(id) {
        var on = listed && listed.placeId === id && listed.state !== "failed" && !pending
        var givenUp = wish === "given" && held.id === id
        if (id === "" || (wish === "wanted" && asked === id) || (on && !givenUp && !asked)) {
            return
        }
        open(id, true)
    }

    // As `play`, for a place asked for by hand: paused, it goes on.
    function go(id) {
        var here = listed && listed.placeId === id && !asked && !pending && wish !== "given"
        if (here && (status.paused || listed.state === "paused")) {
            app.resume()
            return
        }
        play(id)
    }

    // The place, or one station of it.
    function choose(id, stationId) {
        var here = held.id === id && !asked
        var at = here ? held.stations.findIndex(function (s) { return s.id === stationId }) : -1
        if (at >= 0) {
            pick(at)
        } else if (stationId) {
            open(id, true)
            wanted = stationId
        } else {
            go(id)
        }
    }

    // The station `i` of the place held; the one that is on goes on.
    function pick(i) {
        var on = listed && listed.station === held.stations[i].id && listed.state !== "failed"
        // With another station on its way, the one still named gives way to it.
        if (on && wish !== "given" && !pending) {
            app.resume()
            return
        }
        round(i, 1)
    }

    // To the next (1) or the one before (-1) of the place's stations.
    function step(by) {
        var n = held.stations.length
        if (n > 1) {
            round((index + by + n) % n, by)
        }
    }

    // The one held, anew.
    function retry() {
        round(index, 1)
    }

    function round(i, direction) {
        stop()
        // A station of the place held goes before a place still on its way.
        asked = ""
        request = 0
        way = direction
        tried = 1
        start(i)
    }

    function start(i) {
        var id = held.stations[i].id
        passed(sounds())
        passed(id)
        wish = "tuned"
        index = i
        patience.restart()
        failing.stop()
        // One that is still trying only connects anew after a pause.
        if (listed && listed.station === id && listed.state === "retrying") {
            app.pause()
        }
        tuneRequest = app.tuneStation(id)
    }

    function stop() {
        patience.stop()
        failing.stop()
    }

    function drop() {
        stop()
        if (wish === "wanted") {
            asked = ""
        }
        wish = ""
    }

    // The service says nothing else of a yes taken back: the globe asks for it again.
    function refused() {
        drop()
        asked = ""
        revoked = true
    }

    function passOn() {
        var n = held.stations.length
        if (status.paused || n === 0) {
            drop()
        } else if (tried >= n) {
            stop()
            wish = "given"
        } else {
            tried++
            start((index + way + n) % n)
        }
    }

    // The station or song the status names, "" none. From `status` itself: what is bound to
    // it may still be behind while it changes.
    function sounds() {
        var air = status.onAir
        return air ? air.station || air.id : status.song ? status.song.id : ""
    }

    function passed(id) {
        if (id !== "") {
            past[id] = true
        }
    }

    // What the player says of the station tuned.
    function heard(air) {
        past = ({})
        if (air.state === "playing") {
            stop()
            wish = "playing"
            return
        }
        if (wish !== "tuned" && wish !== "tried") {
            return
        }
        wish = "tried"
        if (air.state !== "failed") {
            failing.stop()
        } else if (!failing.running) {
            failing.start()
        }
    }

    function watch() {
        var begins = !!status.paused && !paused
        paused = !!status.paused
        if (begins && wish === "wanted") {
            drop()
            request = 0
            return
        }
        if (wish === "") {
            return
        }
        var air = status.onAir
        var now = sounds()
        if (wish !== "wanted" && station && air && air.placeId && now === station.id) {
            heard(air)
            return
        }
        var old = now === "" ? pending : past[now] && (pending || wish === "given")
        if (old) {
            return
        }
        drop()
        follow()
    }

    function brought() {
        var place = JSON.parse(app.place)
        if (place.id !== asked) {
            return
        }
        asked = ""
        held = place
        var named = wish === "wanted" ? wanted : listed ? listed.station : ""
        var at = Math.max(0, held.stations.findIndex(function (s) { return s.id === named }))
        if (wish === "wanted") {
            round(at, 1)
        } else {
            index = at
        }
    }

    // A station already on (the mode opened again): its place's stations, to step through.
    function follow() {
        if (listed && listed.placeId !== held.id && !asked && !pending && ready) {
            open(listed.placeId, false)
        }
    }

    onStatusChanged: watch()
    onListedPlaceChanged: follow()
    onReadyChanged: follow()

    Timer { id: patience; interval: radio.stationWaitMs; onTriggered: radio.passOn() }
    Timer {
        id: failing
        interval: radio.failedWaitMs
        onTriggered: radio.passOn()
    }

    Connections {
        target: radio.app
        function onLoaded(id, kind, outcome, reason) {
            if ((id === radio.request || id === radio.tuneRequest) && reason === "no-consent") {
                radio.refused()
                return
            }
            if (id !== radio.request) {
                return
            }
            radio.request = 0
            if (outcome === "ok") {
                radio.brought()
                return
            }
            radio.asked = ""
            radio.drop()
        }
    }
}
