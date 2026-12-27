.pragma library

// The stations' names and order, and where they sit on the dial: pure, so a test can read it.
//
//   angles, clockwise from the top      -135° … 135°, open below; 180° is "off"
//   groups                              mixes  |  decades  |  moods

var SPAN = 270
var START = -135
/** A group begins this many steps after the one before ends. */
var GROUP_GAP = 0.6
var CENTURY = 100

var GROUPS = ["mix", "decade", "mood"]

// `de`, `en` in full, `shortDe`, `shortEn` on the ring, `lineDe`, `lineEn` what it plays.
var FIXED = {
    "mixed": { de: "Querbeet", en: "Mixed", shortDe: "Mix", shortEn: "Mix",
        lineDe: "Alles aus der Bibliothek, bunt gemischt", lineEn: "Anything from the library" },
    "loved": { de: "Lieblinge", en: "Loved", shortDe: "♥", shortEn: "♥",
        lineDe: "Favoriten und Songs ab vier Sternen", lineEn: "Favourites and songs rated four or more" },
    "fresh": { de: "Neu dabei", en: "Newly added", shortDe: "Neu", shortEn: "New",
        lineDe: "Die zuletzt hinzugefügten Alben", lineEn: "The albums added last" },
    "dusty": { de: "Lange nicht gehört", en: "Not heard lately", shortDe: "Lang her", shortEn: "Long ago",
        lineDe: "Seit über einem halben Jahr nicht gehört", lineEn: "Not heard for over half a year" },
    "mood:calm": { de: "Ruhig", en: "Calm", shortDe: "ruhig", shortEn: "calm",
        lineDe: "Die ruhigsten Songs", lineEn: "The quietest songs" },
    "mood:awake": { de: "Wach", en: "Awake", shortDe: "wach", shortEn: "awake",
        lineDe: "Die Songs mit dem meisten Schwung", lineEn: "The songs with the most drive" },
    "mood:dark": { de: "Dunkel", en: "Dark", shortDe: "dunkel", shortEn: "dark",
        lineDe: "Die dunkelsten Songs", lineEn: "The darkest songs" },
    "mood:bright": { de: "Hell", en: "Bright", shortDe: "hell", shortEn: "bright",
        lineDe: "Die hellsten Songs", lineEn: "The brightest songs" }
}

var DECADE_PREFIX = "decade:"

function yearOf(id) {
    return parseInt(id.substring(DECADE_PREFIX.length))
}

// Two digits, but the whole year where two centuries would be called the same.
function named(station, years) {
    var fixed = FIXED[station.id]
    if (fixed) {
        return Object.assign({ id: station.id, kind: station.kind }, fixed)
    }
    var year = yearOf(station.id)
    var twice = years.filter(function (other) { return other % CENTURY === year % CENTURY }).length > 1
    var short_ = twice ? String(year) : ("0" + year % CENTURY).slice(-2)
    return {
        id: station.id, kind: station.kind,
        de: short_ + "er", en: short_ + "s", shortDe: short_, shortEn: short_,
        lineDe: "Songs von " + year + " bis " + (year + 9), lineEn: "Songs from " + year + " to " + (year + 9)
    }
}

// Stations without names (a newer service) are left out.
function sorted(list) {
    var known = list.filter(function (s) { return FIXED[s.id] !== undefined || s.id.indexOf(DECADE_PREFIX) === 0 })
    var years = known.filter(function (s) { return s.kind === "decade" }).map(function (s) { return yearOf(s.id) })
    var order = Object.keys(FIXED)
    var rank = function (s) { return s.kind === "decade" ? yearOf(s.id) : order.indexOf(s.id) }
    known.sort(function (a, b) { return GROUPS.indexOf(a.kind) - GROUPS.indexOf(b.kind) || rank(a) - rank(b) })
    return known.map(function (s) { return named(s, years) })
}

/** The angle of each station of a sorted list. */
function angles(list) {
    var at = 0
    var places = list.map(function (s, i) {
        if (i > 0) {
            at += s.kind === list[i - 1].kind ? 1 : 1 + GROUP_GAP
        }
        return at
    })
    return places.map(function (place) { return at > 0 ? START + SPAN * place / at : 0 })
}

/** The place in `angles` nearest to `angle` (-180 … 180); -1 for none. */
function nearest(angles, angle) {
    var best = -1
    angles.forEach(function (one, i) {
        if (best < 0 || Math.abs(one - angle) < Math.abs(angles[best] - angle)) {
            best = i
        }
    })
    return best
}

/** The angle of the point (x, y) seen from (0, 0), clockwise from the top. */
function angleOf(x, y) {
    return Math.atan2(x, -y) * 180 / Math.PI
}

/** The point at `angle` and `radius` around (cx, cy). */
function point(cx, cy, radius, angle) {
    var a = angle * Math.PI / 180
    return { x: cx + radius * Math.sin(a), y: cy - radius * Math.cos(a) }
}

// A box for `text` outside the ring at `angle`, kept within the dial.
function box(dial, angle, width) {
    var a = angle * Math.PI / 180
    var anchor = point(dial.side / 2, dial.side / 2, dial.label, angle)
    var x = anchor.x + Math.sin(a) * width / 2 - width / 2
    var y = anchor.y - Math.cos(a) * dial.height / 2 - dial.height / 2
    return {
        x: Math.max(0, Math.min(dial.side - width, x)),
        y: Math.max(0, Math.min(dial.side - dial.height, y)),
        width: width, height: dial.height
    }
}

function apart(a, b) {
    return a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y
}

// Clear of the knob: the nearest point of the box lies outside it.
function clear(dial, b) {
    var c = dial.side / 2
    var dx = Math.max(b.x - c, 0, c - b.x - b.width)
    var dy = Math.max(b.y - c, 0, c - b.y - b.height)
    return Math.sqrt(dx * dx + dy * dy) >= dial.knob
}

/**
 * Where each name goes: `dial` {side, label (radius), knob (radius), height (of a line),
 * measure(text)}, `first` the places that get their full name if it fits, in this order.
 * Returns [{x, y, width, height, text, shown}]; no two shown ones cover each other.
 */
function labels(dial, list, places, first, german) {
    var out = list.map(function () { return { x: 0, y: 0, width: 0, height: 0, text: "", shown: false } })
    var taken = []
    var place = function (i, text) {
        var b = box(dial, places[i], Math.ceil(dial.measure(text)))
        if (!clear(dial, b) || !taken.every(function (other) { return apart(b, other) })) {
            return false
        }
        taken.push(b)
        out[i] = Object.assign(b, { text: text, shown: true })
        return true
    }
    var shortName = function (i) { return german ? list[i].shortDe : list[i].shortEn }
    var fullName = function (i) { return german ? list[i].de : list[i].en }

    first.filter(function (i) { return i >= 0 && i < list.length }).forEach(function (i) {
        if (!out[i].shown && !place(i, fullName(i))) {
            place(i, shortName(i))
        }
    })
    // The decades first: their short names are all they have.
    var rest = list.map(function (s, i) { return i })
    rest.sort(function (a, b) { return (list[b].kind === "decade") - (list[a].kind === "decade") || a - b })
    rest.forEach(function (i) {
        if (!out[i].shown) {
            place(i, shortName(i))
        }
    })
    return out
}
