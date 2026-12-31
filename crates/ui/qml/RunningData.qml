import QtQuick
import "running.js" as Running

// The waveform and bars of the songs the running waveform shows, asked for as they are
// wanted and forgotten once they are not.
QtObject {
    id: data

    /** The KlangApp object; null asks for nothing. */
    property var app: null
    /** The ids of the songs shown. */
    property var wanted: []

    /** Per id {rate, low, mid, high}, null for a song without; per id its bar lines. */
    property var waves: ({})
    property var bars: ({})
    /** The load's reason, per id whose waveform failed. */
    property var failed: ({})

    property var waveAsks: ({})
    // The bars are asked for one at a time: a newer load would replace an older one.
    property int gridRequest: 0
    property string gridSong: ""

    function put(map, id, value) {
        var next = Object.assign({}, data[map])
        next[id] = value
        data[map] = next
    }

    function ask() {
        if (!app) {
            return
        }
        wanted.forEach(function (id) {
            if (waves[id] === undefined && failed[id] === undefined && !waveAsks[id]) {
                waveAsks[id] = app.loadWaveFine(id)
            }
        })
        askGrid()
    }

    function askGrid() {
        if (gridRequest !== 0 || !app) {
            return
        }
        var missing = wanted.filter(function (id) { return bars[id] === undefined })
        if (missing.length > 0) {
            gridSong = missing[0]
            gridRequest = app.loadGrid(gridSong)
        }
    }

    function forget() {
        var keep = function (map) {
            var kept = {}
            wanted.forEach(function (id) {
                if (data[map][id] !== undefined) {
                    kept[id] = data[map][id]
                }
            })
            data[map] = kept
        }
        keep("waves")
        keep("bars")
        keep("failed")
    }

    function takeWave() {
        var fine = JSON.parse(app.waveFine)
        if (wanted.indexOf(fine.id) >= 0) {
            put("waves", fine.id, Running.decoded(fine))
        }
    }

    // Also the grid another one asked for.
    function takeGrid() {
        var grid = JSON.parse(app.grid)
        if (wanted.indexOf(grid.id) >= 0) {
            put("bars", grid.id, grid.bars)
        }
    }

    function waveEnded(request, outcome, why) {
        var song = Object.keys(waveAsks).find(function (id) { return waveAsks[id] === request })
        if (song === undefined) {
            return
        }
        delete waveAsks[song]
        if (outcome === "failed") {
            put("failed", song, why)
        } else if (outcome === "empty") {
            put("waves", song, null)
        } else {
            takeWave()
        }
    }

    function gridEnded(request, outcome) {
        if (request !== gridRequest) {
            return
        }
        gridRequest = 0
        if (outcome === "replaced") {
            // Another one asks for a grid just now: after it.
            again.restart()
            return
        }
        if (outcome === "ok") {
            takeGrid()
        }
        if (bars[gridSong] === undefined) {
            put("bars", gridSong, [])
        }
        askGrid()
    }

    property Timer again: Timer {
        interval: 700
        onTriggered: data.askGrid()
    }

    property Connections heard: Connections {
        target: data.app
        function onWaveFineChanged() { data.takeWave() }
        function onGridChanged() { data.takeGrid() }
        function onLoaded(id, kind, outcome, why) {
            if (kind === "waveFine") {
                data.waveEnded(id, outcome, why)
            } else if (kind === "grid") {
                data.gridEnded(id, outcome)
            }
        }
    }

    onWantedChanged: {
        forget()
        ask()
    }
    onAppChanged: ask()
}
