.pragma library

// The queue as a railway line. A stop is where a song begins; times are seconds from the
// start of the current song (passed stops below 0). Draws nothing.
//
//     -d(a)        0      position          d(b)            d(b)+d(c)
//    ──[a]────────[b]──────[train]──────────[c]─────────────[end]═╡ ┄┄┄
//     passed       now                      ahead            terminus

var State = { Passed: "passed", Now: "now", Ahead: "ahead" }

// Passed stops that stay on the line.
var KEPT = 2
// A song of this length gets at least the room a label needs: shorter ones are not to scale.
var SHORT_S = 150
// Times closer than this are the same: a terminus dropped where it was changes nothing.
var SAME_S = 1

// The stops of a queue's `entries`, the song of `current` (a key, or null before the first)
// lasting `length` s. A broken song is passed over by the player: it takes no time.
function stops(entries, current, length) {
    var at = entries.findIndex(function (e) { return e.key === current })
    var out = entries.slice(Math.max(0, at - KEPT)).map(function (e) {
        var index = entries.indexOf(e)
        var long = e.key === current && length > 0 ? length : e.song.duration || 0
        return { key: e.key, id: e.song.id, title: e.song.title, artist: e.song.artist,
                 duration: e.broken ? 0 : long, broken: e.broken === true, next: e.next === true,
                 state: index < at ? State.Passed : index === at ? State.Now : State.Ahead, start: 0 }
    })

    var now = at < 0 ? 0 : out.findIndex(function (s) { return s.state === State.Now })
    for (var i = now + 1; i < out.length; i++) {
        out[i].start = out[i - 1].start + out[i - 1].duration
    }
    for (var j = now - 1; j >= 0; j--) {
        out[j].start = out[j + 1].start - out[j].duration
    }
    return out
}

// The queue as the 3D ride takes it: the songs the player does not pass over, with what the
// `catalog` knows of their sound.
function ride(entries, catalog) {
    var known = {}
    catalog.forEach(function (s) { known[s.id] = s })
    return entries.filter(function (e) { return !e.broken }).map(function (e) {
        var song = e.song
        var sound = known[song.id] || {}
        return { key: e.key, id: song.id, title: song.title, genre: song.genre, genres: song.genres,
                 bpm: song.bpm || sound.bpm || 0, energy: sound.energy, valence: sound.valence }
    })
}

// When the last song ends.
function endOf(list) {
    var last = list[list.length - 1]
    return last ? last.start + last.duration : 0
}

// The clock time (epoch s) of `t`, when the current song is `position` s old at `now`.
// `ratio`: song seconds per second heard (tempo), 1 if none.
function when(t, position, now, ratio) {
    return now + (t - position) / (ratio || 1)
}

// "03:14"
function hhmm(epoch) {
    var d = new Date(epoch * 1000)
    var two = function (n) { return String(n).padStart(2, "0") }
    return two(d.getHours()) + ":" + two(d.getMinutes())
}

// Where the stops lie, in px from the first: distance is duration, filling `room` if it can,
// but never closer than `gap`. {xs, ts, end, endT, k (px per s)}
function layout(list, room, gap) {
    var total = list.reduce(function (sum, s) { return sum + s.duration }, 0)
    var k = Math.max(total > 0 ? room / total : 0, gap / SHORT_S)
    var x = 0
    var xs = []
    var ts = []
    for (var i = 0; i < list.length; i++) {
        xs.push(x)
        ts.push(list[i].start)
        x += Math.max(gap, list[i].duration * k)
    }
    return { xs: xs, ts: ts, end: x, endT: endOf(list), k: k }
}

// The same for rows of one height: the upright line is not to scale.
function rows(list, height, typical) {
    return { xs: list.map(function (s, i) { return i * height }), ts: list.map(function (s) { return s.start }),
             end: list.length * height, endT: endOf(list), k: height / typical }
}

// Piecewise linear between the stops; beyond both ends at the scale `k`.
function between(from, to, ends, endTo, value, slope) {
    var n = from.length
    if (n === 0) {
        return 0
    }
    if (value >= ends) {
        return endTo + (value - ends) * slope
    }
    if (value <= from[0]) {
        return to[0] + (value - from[0]) * slope
    }
    var i = n - 1
    while (from[i] > value) {
        i--
    }
    var next = i + 1 < n ? from[i + 1] : ends
    var nextTo = i + 1 < n ? to[i + 1] : endTo
    return next > from[i] ? to[i] + (value - from[i]) / (next - from[i]) * (nextTo - to[i]) : to[i]
}

function xOf(plan, t) {
    return between(plan.ts, plan.xs, plan.endT, plan.end, t, plan.k)
}

function timeOf(plan, x) {
    return between(plan.xs, plan.ts, plan.end, plan.endT, x, plan.k > 0 ? 1 / plan.k : 0)
}

// The keys a terminus moved to `t` takes off the line: songs to come that begin at or
// after it.
function beyond(list, t) {
    return list.filter(function (s) { return s.state === State.Ahead && s.start >= t - SAME_S })
        .map(function (s) { return s.key })
}

// The songs of `found` ([{id, duration}], nearest first) that carry the line from `from`
// to `until`; the one crossing `until` is the last.
function extension(found, from, until) {
    var ids = []
    var end = from
    for (var i = 0; i < found.length && end < until - SAME_S; i++) {
        ids.push(found[i].id)
        end += found[i].duration || SHORT_S
    }
    return ids
}

// What a song to add should sound like: the last one of the line the catalog knows, else
// the middle at the last one's tempo.
function anchor(entries, catalog) {
    var byId = {}
    catalog.forEach(function (s) { byId[s.id] = s })
    for (var i = entries.length - 1; i >= 0; i--) {
        if (byId[entries[i].song.id]) {
            return byId[entries[i].song.id]
        }
    }
    var last = entries[entries.length - 1]
    return { valence: 0.5, energy: 0.5, bpm: last ? last.song.bpm || 0 : 0 }
}

// The key `key` goes in front of when dropped at `x` px (-1: the end); undefined when that
// leaves it where it is. A passed stop moves only when dropped ahead of the `train` (px); a
// stop to come dropped behind it goes right in front of the songs to come.
function dropBefore(list, xs, key, x, train) {
    var from = list.findIndex(function (s) { return s.key === key })
    if (from < 0 || (list[from].state !== State.Ahead && x <= train)) {
        return undefined
    }
    var to = list.findIndex(function (s, i) {
        return s.key !== key && s.state === State.Ahead && xs[i] > x
    })
    var before = to < 0 ? -1 : list[to].key
    var follower = from + 1 < list.length ? list[from + 1].key : -1
    if (list[from].state === State.Ahead && before === follower) {
        return undefined
    }
    return before
}

// The same for one step left (by -1) or right (by 1) among the songs to come.
function stepBefore(list, key, by) {
    var from = list.findIndex(function (s) { return s.key === key })
    if (from < 0 || list[from].state !== State.Ahead) {
        return undefined
    }
    var other = list[from + by]
    if (!other || other.state !== State.Ahead) {
        return undefined
    }
    if (by < 0) {
        return other.key
    }
    return from + 2 < list.length ? list[from + 2].key : -1
}

// The queue's `keys` with those `gone` (taken off before) still where `order` had them.
function merged(order, keys, gone) {
    var out = keys.filter(function (k) { return gone.indexOf(k) < 0 })
    order.forEach(function (key, at) {
        if (gone.indexOf(key) < 0) {
            return
        }
        var after = at - 1
        while (after >= 0 && out.indexOf(order[after]) < 0) {
            after--
        }
        out.splice(after < 0 ? 0 : out.indexOf(order[after]) + 1, 0, key)
    })
    return out
}

// Where an undo puts `key` back: before the first key behind it in `order` that is `left`
// in the queue (-1: at the end).
function placeOf(order, key, left) {
    var behind = order.slice(order.indexOf(key) + 1)
    var found = behind.find(function (k) { return left.indexOf(k) >= 0 })
    return found === undefined ? -1 : found
}
