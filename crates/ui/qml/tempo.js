.pragma library
.import "comingqueue.js" as Coming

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

// The tempo the keys and commands may change: none with no song on (the button is hidden
// then), where the next song would start at another speed unseen.
function changeable(app) {
    var status = JSON.parse(app.status)
    return Coming.heard(status, JSON.parse(app.queue)).song ? of(status) : null
}

// Faster or slower by `change`, as the keys do; nothing where the tempo cannot change.
function nudge(app, change) {
    var now = changeable(app)
    if (now !== null) {
        set(app, now + change)
    }
}

function reset(app) {
    if (changeable(app) !== null) {
        set(app, NORMAL)
    }
}
