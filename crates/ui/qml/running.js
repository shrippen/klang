.pragma library

// The maths of the running waveform: what a song's second is on the axis of the display, and
// which songs the display shows.
//
// The axis runs in the seconds heard. A lane is one song on it, given by `points`
// [[axis, song second]]: between two points the song runs evenly, outside them at its own speed.
//
//    axis    0 ─────────── 182 ────────── 190        (the mix starts at 182)
//    upper   0 ─────────── 182 ── 189.9 ──┘          the song going out, faster or slower
//    lower                 4 ──────────── 12 ──▶     the next one, from its entry
//
// So bars that are heard together stand one under the other.

// The characters of the levels, the quietest first (the player's, see waveform.rs).
var ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"

// Seconds of the axis a zoom level shows, and the step the wheel takes.
var SPAN_S = 12
var LEAST_S = 4
var MOST_S = 30
var ZOOM = 1.25
// Where the head stands, as a share of the width.
var HEAD = 1 / 3
// Seconds of song one piece of the drawing covers.
var TILE_S = 4

// Levels 0..1 of a band's string.
function levels(text) {
    var out = []
    for (var i = 0; i < text.length; i++) {
        out.push(ALPHABET.indexOf(text.charAt(i)) / (ALPHABET.length - 1))
    }
    return out
}

// {rate, low, mid, high} with the bands as numbers, or null for a song without.
function decoded(fine) {
    if (!fine.rate || !fine.low) {
        return null
    }
    return { rate: fine.rate, low: levels(fine.low), mid: levels(fine.mid), high: levels(fine.high) }
}

// The value of column `to` where column `from` is `at`, in the line through `points`.
function along(points, from, to, at) {
    var first = points[0]
    var last = points[points.length - 1]
    if (at <= first[from]) {
        return first[to] + (at - first[from])
    }
    if (at >= last[from]) {
        return last[to] + (at - last[from])
    }
    var i = 1
    while (points[i][from] < at) {
        i++
    }
    var a = points[i - 1]
    var b = points[i]
    var width = b[from] - a[from]
    return width > 0 ? a[to] + (b[to] - a[to]) * (at - a[from]) / width : b[to]
}

function axisOf(lane, second) {
    return along(lane.points, 1, 0, second)
}

function secondOf(lane, axis) {
    return along(lane.points, 0, 1, axis)
}

// The lane of one side of a mix's path (1: going out, 2: coming in), its axis moved by `shift`.
function side(path, column, shift) {
    return path.map(function (p) { return [p[0] + shift, p[column]] })
}

function lane(song, points, begins, ends) {
    return { id: song.id, title: song.title, points: points, begins: begins, ends: ends }
}

// What to show for `status`, `back` and `ahead` seconds around the head:
// {lanes: [upper, lower?], lead, now}. `lead` is the lane of the song playing, `now` the
// axis at its second. `lanes` is empty without a song.
function scene(status, back, ahead) {
    var song = status.song
    if (!song) {
        return { lanes: [], lead: null, now: 0 }
    }
    var mixed = status.mixed
    if (mixed && mixed.to.id === song.id) {
        var scene = after(mixed, status.position, back)
        if (scene) {
            return scene
        }
    }
    return before(song, status.next ? status.next.mix : null, status.position, ahead, status.length)
}

// Just after a mix: the song that went out is above until it has left the display.
function after(mixed, position, back) {
    var path = mixed.path
    var start = path[0]
    // The mix ends where the song going out stands still: a tempo gliding back adds points.
    var over = path.length - 1
    while (over > 0 && path[over - 1][1] === path[over][1]) {
        over--
    }
    var end = path[over]
    var incoming = lane(mixed.to, side(path, 2, 0), start[2], Infinity)
    // Not the 0 before the engine has said where the song is.
    var now = axisOf(incoming, Math.max(position, start[2]))
    if (end[0] < now - back) {
        return null
    }
    var outgoing = lane(mixed.from, side(path, 1, 0), 0, end[1])
    return { lanes: [outgoing, incoming], lead: incoming, now: now }
}

// The song playing, and the next below it once the mix is in sight. Until the mix starts
// the axis is the song's own seconds.
function before(song, mix, position, ahead, length) {
    var alone = lane(song, [[0, 0]], 0, length || song.duration || Infinity)
    if (!mix || mix.from.id !== song.id) {
        return { lanes: [alone], lead: alone, now: position }
    }
    var path = mix.path
    var start = path[0]
    var shift = start[1]
    var outgoing = lane(mix.from, side(path, 1, shift), 0, path[path.length - 1][1])
    var now = axisOf(outgoing, position)
    var lanes = [outgoing]
    if (shift < now + ahead) {
        lanes.push(lane(mix.to, side(path, 2, shift), start[2], Infinity))
    }
    return { lanes: lanes, lead: outgoing, now: now }
}

// The second a jump by one bar goes to, from `position`: the bar line before or after, or
// five seconds without bars.
var JUMP_S = 5
// Within this of a bar line one counts as on it.
var NEAR_S = 0.5

function barStep(bars, position, direction) {
    if (!bars || bars.length === 0) {
        return Math.max(0, position + direction * JUMP_S)
    }
    if (direction > 0) {
        for (var i = 0; i < bars.length; i++) {
            if (bars[i] > position + 0.05) {
                return bars[i]
            }
        }
        return position + JUMP_S
    }
    for (var j = bars.length - 1; j >= 0; j--) {
        if (bars[j] < position - NEAR_S) {
            return bars[j]
        }
    }
    return 0
}

// The bar lines of `grid` to go by: without those around which the count slipped.
function sureBars(grid) {
    var unsure = grid.unsure || []
    return grid.bars.filter(function (at, index) { return unsure.indexOf(index) < 0 })
}

// The second from which bars have no number any more: past a slip the count is not known.
function numberedUntil(grid) {
    var unsure = grid.unsure || []
    return unsure.length > 0 ? grid.bars[unsure[0]] : Infinity
}

// The bar (from 1) at `second`, 0 before the first.
function barAt(bars, second) {
    var n = 0
    while (bars && n < bars.length && bars[n] <= second) {
        n++
    }
    return n
}

function clamp(value, low, high) {
    return Math.max(low, Math.min(high, value))
}

function zoomed(span, direction) {
    return clamp(direction > 0 ? span / ZOOM : span * ZOOM, LEAST_S, MOST_S)
}

// The step between the marks of the time axis, for `span` seconds across: wider where
// marks of a step would stand closer than `room` pixels, as in a small preview.
var STEPS = [1, 2, 4, 5, 10, 30]
function markStep(span, pixels, room) {
    var least = span <= 6 ? 1 : span <= 12 ? 2 : span <= 24 ? 5 : 10
    for (var i = 0; i < STEPS.length - 1; i++) {
        if (STEPS[i] >= least && STEPS[i] * pixels >= room) {
            return STEPS[i]
        }
    }
    return STEPS[STEPS.length - 1]
}

function clock(seconds) {
    var s = Math.max(0, Math.floor(seconds))
    var rest = s % 60
    return Math.floor(s / 60) + ":" + (rest < 10 ? "0" : "") + rest
}

// A made-up song for a still picture to choose from.
function posed() {
    var low = [], mid = [], high = []
    var bars = []
    for (var i = 0; i < 50 * 24; i++) {
        var beat = Math.pow(1 - (i % 25) / 25, 3)
        low.push(0.25 + 0.7 * beat)
        mid.push(0.2 + 0.25 * Math.abs(Math.sin(i / 37)))
        high.push(0.05 + 0.2 * (i % 25 > 12 ? beat + 0.4 : 0.1))
    }
    for (var s = 0; s < 24; s += 2) {
        bars.push(s)
    }
    return { wave: { rate: 50, low: low, mid: mid, high: high }, bars: bars }
}
