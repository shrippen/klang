.pragma library

// The songs' tempo for every place that shows, steps or counts it. `status` is the parsed
// status; its `tempo` is in percent, null where it cannot be changed (no button asked for,
// radio, a mode's own sound).

var NORMAL = 100
var MIN = 50
var MAX = 200
var STEP = 5
var PRESETS = [50, 75, 100, 125, 150, 200]

function of(status) {
    return status.tempo || null
}

// Song seconds per second heard: 90 s of song at ratio 1.5 last 60 s.
function ratio(status) {
    return (of(status) || NORMAL) / NORMAL
}

function label(percent) {
    return percent + " %"
}

function set(app, percent) {
    app.setTempo(Math.max(MIN, Math.min(MAX, percent)))
}

// Faster or slower by `change`, as the keys do; nothing where the tempo is fixed.
function nudge(app, change) {
    var now = of(JSON.parse(app.status))
    if (now !== null) {
        set(app, now + change)
    }
}

function reset(app) {
    if (of(JSON.parse(app.status)) !== null) {
        set(app, NORMAL)
    }
}
