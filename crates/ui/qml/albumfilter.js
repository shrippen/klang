.pragma library
.import "lang.js" as Lang
.import "albums.js" as Albums
.import "booklet.js" as Rows

// Filters that combine and a sort by two keys over the whole library, and the filters kept.
//
//   picks  [{kind, value}]   values of one kind are OR, kinds are AND
//   order  [{key, desc}]     the first key, then the second
//
// prepare(albums) reads each album once; view(library, picks, order) is one change: the albums
// that match, in order, and per kind the values left with their number of albums.

var KIND = { decade: "decade", genre: "genre", mood: "mood", type: "type", label: "label",
             heard: "heard", starred: "starred", rating: "rating" }
var KINDS = Object.keys(KIND)

// Last heard: within a month, or longer ago than half a year.
var HEARD = { never: "never", old: "old", month: "month" }
var MONTH_DAYS = 31
var HALF_YEAR_DAYS = 182

var MOST_STARS = 5
var MOST_KEPT = 24
var NAME_LENGTH = 40

// The sort keys and the direction each begins with.
var SORTS = [
    { key: "artist", desc: false, de: "Künstler", en: "Artist" },
    { key: "year", desc: false, de: "Jahr", en: "Year" },
    { key: "name", desc: false, de: "Titel", en: "Title" },
    { key: "plays", desc: true, de: "Oft gehört", en: "Most played" },
    { key: "heard", desc: true, de: "Zuletzt gehört", en: "Last heard" },
    { key: "rating", desc: true, de: "Bewertung", en: "Rating" }
]
var TEXT_KEYS = ["artist", "name"]

// What the popup offers, and which kinds each part holds.
var SECTIONS = [
    { id: "decade", de: "Jahrzehnt", en: "Decade", kinds: [KIND.decade] },
    { id: "genre", de: "Genre", en: "Genre", kinds: [KIND.genre] },
    { id: "mood", de: "Stimmung", en: "Mood", kinds: [KIND.mood] },
    { id: "type", de: "Art", en: "Type", kinds: [KIND.type] },
    { id: "label", de: "Label", en: "Label", kinds: [KIND.label] },
    { id: "heard", de: "Zuletzt gehört", en: "Last heard", kinds: [KIND.heard] },
    { id: "marks", de: "Sterne/Favorit", en: "Stars/Starred", kinds: [KIND.starred, KIND.rating] }
]

var TYPE_NAMES = { Compilation: ["Sammlung", "Compilation"], Live: ["Live", "Live"],
                   Soundtrack: ["Soundtrack", "Soundtrack"], Remix: ["Remix", "Remix"] }

function defaultOrder() { return [{ key: "artist", desc: false }, { key: "year", desc: false }] }

function sortNamed(key) { return SORTS.find(function (one) { return one.key === key }) }

// ---- the albums ---------------------------------------------------------------------

function yearOf(album) { return album.originalYear || album.year || 0 }

function listed(many, one) {
    return many && many.length > 0 ? many : (one ? [one] : [])
}

function typesOf(album) {
    var types = (album.types || []).map(Albums.kindName)
    if (album.compilation && types.indexOf(Albums.COMPILATION) < 0) {
        types.push(Albums.COMPILATION)
    }
    return types
}

function heardOf(album) {
    var days = album.lastDays
    if (days === null || days === undefined) {
        return [HEARD.never]
    }
    if (days <= MONTH_DAYS) {
        return [HEARD.month]
    }
    return days > HALF_YEAR_DAYS ? [HEARD.old] : []
}

// The values an album has of each kind.
function valuesOf(album) {
    var year = yearOf(album)
    var stars = []
    for (var n = 1; n <= (album.rating || 0); n++) {
        stars.push(n)
    }
    return {
        decade: year > 0 ? [Rows.decadeOf(year)] : [],
        genre: listed(album.genres, album.genre),
        mood: album.moods || [],
        type: typesOf(album),
        label: album.labels || [],
        heard: heardOf(album),
        starred: album.starred ? [true] : [],
        rating: stars
    }
}

// Decades newest first, stars most first, heard as named, words A to Z.
function ordered(kind, values) {
    if (kind === KIND.decade || kind === KIND.rating) {
        return values.sort(function (a, b) { return b - a })
    }
    if (kind === KIND.heard) {
        var order = [HEARD.never, HEARD.old, HEARD.month]
        return values.sort(function (a, b) { return order.indexOf(a) - order.indexOf(b) })
    }
    return kind === KIND.starred ? values : values.sort(function (a, b) { return a.localeCompare(b) })
}

// Values become numbers, their place in `words[kind]`, and each album holds them in the order
// of KINDS: a change then only counts and looks up.
function prepare(albums) {
    var read = albums.map(valuesOf)
    var codes = read.map(function () { return new Array(KINDS.length) })
    var words = {}
    var has = {}
    for (var k = 0; k < KINDS.length; k++) {
        var kind = KINDS[k]
        var all = new Set()
        for (var i = 0; i < read.length; i++) {
            var values = read[i][kind]
            for (var v = 0; v < values.length; v++) {
                all.add(values[v])
            }
        }
        words[kind] = ordered(kind, Array.from(all))
        var code = new Map(words[kind].map(function (value, at) { return [value, at] }))
        var coded = function (value) { return code.get(value) }
        for (var at = 0; at < read.length; at++) {
            codes[at][k] = read[at][kind].map(coded)
        }
        has[kind] = words[kind].length > 0
    }
    // All never heard says nothing.
    has.heard = albums.some(function (album) { return album.lastDays !== null && album.lastDays !== undefined })
    return { albums: albums, words: words, codes: codes, has: has, ranks: {}, sorted: {} }
}

function sectionOf(kind) {
    return SECTIONS.find(function (section) { return section.kinds.indexOf(kind) >= 0 }).id
}

function sections(library) {
    return SECTIONS.filter(function (section) {
        return section.kinds.some(function (kind) { return library.has[kind] })
    })
}

// ---- one change ---------------------------------------------------------------------

// Per kind of KINDS, which of its values are wanted; null: none picked.
function wanted(library, picks) {
    var want = KINDS.map(function () { return null })
    picks.forEach(function (pick) {
        var k = KINDS.indexOf(pick.kind)
        want[k] = want[k] || library.words[pick.kind].map(function () { return false })
        var code = library.words[pick.kind].indexOf(pick.value)
        if (code >= 0) {
            want[k][code] = true
        }
    })
    return want
}

function any(codes, want) {
    for (var i = 0; i < codes.length; i++) {
        if (want[codes[i]]) {
            return true
        }
    }
    return false
}

function count(tally, codes) {
    for (var i = 0; i < codes.length; i++) {
        tally[codes[i]]++
    }
}

// A value counts the albums that pass every *other* kind and have it.
function view(library, picks, order) {
    var want = wanted(library, picks)
    var picked = KINDS.map(function (kind, k) { return k }).filter(function (k) { return want[k] !== null })
    var tally = KINDS.map(function (kind) { return library.words[kind].map(function () { return 0 }) })

    var all = sorted(library, order)
    var hits = []
    for (var i = 0; i < all.length; i++) {
        var of = library.codes[all[i]]
        // More than one kind failed is as good as all.
        var misses = 0
        var missed = 0
        for (var p = 0; p < picked.length && misses < 2; p++) {
            if (!any(of[picked[p]], want[picked[p]])) {
                misses++
                missed = picked[p]
            }
        }
        if (misses === 1) {
            count(tally[missed], of[missed])
            continue
        }
        if (misses === 0) {
            hits.push(library.albums[all[i]])
            for (var k = 0; k < of.length; k++) {
                count(tally[k], of[k])
            }
        }
    }

    var facets = {}
    KINDS.forEach(function (kind, k) { facets[kind] = entries(library, kind, tally[k]) })
    return { albums: hits, facets: facets }
}

// The values left, in their order.
function entries(library, kind, tally) {
    var out = []
    if (!library.has[kind]) {
        return out
    }
    for (var i = 0; i < tally.length; i++) {
        if (tally[i] > 0) {
            out.push({ kind: kind, value: library.words[kind][i], count: tally[i] })
        }
    }
    return out
}

// ---- sorting ------------------------------------------------------------------------

function keyOf(album, key) {
    if (key === "artist") {
        return album.artist || null
    }
    if (key === "name") {
        return album.name || null
    }
    if (key === "year") {
        return yearOf(album) || null
    }
    if (key === "plays") {
        return album.plays || 0
    }
    if (key === "rating") {
        return album.rating || null
    }
    // Heard: the later, the higher.
    return album.lastDays === null || album.lastDays === undefined ? null : -album.lastDays
}

// Each album's place by `key`, -1 without one. Ranked once: comparing words is slow.
function ranks(library, key) {
    if (library.ranks[key]) {
        return library.ranks[key]
    }
    var values = library.albums.map(function (album) { return keyOf(album, key) })
    var compare = TEXT_KEYS.indexOf(key) >= 0
        ? function (a, b) { return String(a).localeCompare(String(b)) }
        : function (a, b) { return a - b }
    // Each value once: many albums share an artist.
    var known = Array.from(new Set(values.filter(function (value) { return value !== null }))).sort(compare)
    var rank = new Map()
    var next = -1
    known.forEach(function (value, at) {
        // Words that differ may still sort as one.
        if (at === 0 || compare(known[at - 1], value) !== 0) {
            next++
        }
        rank.set(value, next)
    })
    library.ranks[key] = values.map(function (value) { return value === null ? -1 : rank.get(value) })
    return library.ranks[key]
}

// Without a value an album comes last, whatever the direction.
function places(a, b, desc) {
    if (a === b) {
        return 0
    }
    if (a < 0 || b < 0) {
        return a < 0 ? 1 : -1
    }
    return desc ? b - a : a - b
}

// The whole library in `order`, sorted once: a change only picks from it.
function sorted(library, order) {
    var name = order.map(function (by) { return by.key + (by.desc ? "-" : "+") }).join()
    if (library.sorted[name]) {
        return library.sorted[name]
    }
    var first = ranks(library, order[0].key)
    var then = ranks(library, order[1].key)
    var all = library.albums.map(function (album, at) { return at })
    all.sort(function (a, b) {
        // Ties keep the library's order.
        return places(first[a], first[b], order[0].desc) || places(then[a], then[b], order[1].desc) || a - b
    })
    library.sorted[name] = all
    return all
}

// ---- picking and naming -------------------------------------------------------------

function isPick(pick, kind, value) { return pick.kind === kind && pick.value === value }

function picked(picks, kind, value) {
    return picks.some(function (pick) { return isPick(pick, kind, value) })
}

// "At least n stars" has one value: another takes its place.
function toggle(picks, kind, value) {
    if (picked(picks, kind, value)) {
        return picks.filter(function (pick) { return !isPick(pick, kind, value) })
    }
    var others = kind === KIND.rating ? picks.filter(function (pick) { return pick.kind !== kind }) : picks
    return others.concat([{ kind: kind, value: value }])
}

function valueName(kind, value) {
    if (kind === KIND.decade) {
        return Rows.decadeName(value)
    }
    if (kind === KIND.type) {
        var names = TYPE_NAMES[value]
        return names ? Lang.t(names[0], names[1]) : value
    }
    if (kind === KIND.heard) {
        return value === HEARD.never ? Lang.t("Nie gehört", "Never heard")
            : value === HEARD.old ? Lang.t("Über ein halbes Jahr her", "Over half a year ago")
            : Lang.t("Im letzten Monat", "In the last month")
    }
    if (kind === KIND.starred) {
        return Lang.t("Favoriten", "Starred")
    }
    if (kind === KIND.rating) {
        return value === 1 ? Lang.t("ab 1 Stern", "1 star or more")
            : Lang.t("ab %1 Sternen", "%1 stars or more").arg(value)
    }
    return String(value)
}

// A chip stands alone: moods and labels say what they are.
function chipName(pick) {
    var name = valueName(pick.kind, pick.value)
    if (pick.kind === KIND.mood) {
        return Lang.t("Stimmung: %1", "Mood: %1").arg(name)
    }
    return pick.kind === KIND.label ? Lang.t("Label: %1", "Label: %1").arg(name) : name
}

function suggest(picks) {
    var name = picks.map(function (pick) { return valueName(pick.kind, pick.value) }).join(", ")
    return name.length > NAME_LENGTH ? name.slice(0, NAME_LENGTH - 1) + "…" : name
}

// ---- kept filters -------------------------------------------------------------------

function soundPick(pick) {
    if (!pick || KINDS.indexOf(pick.kind) < 0) {
        return false
    }
    return ["string", "number", "boolean"].indexOf(typeof pick.value) >= 0
}

function soundOrder(order) {
    return Array.isArray(order) && order.length === 2 && order.every(function (one) {
        return !!one && !!sortNamed(one.key)
    })
}

// What is not a kept filter is left out; a broken text keeps none.
function parse(text) {
    var read
    try {
        read = JSON.parse(text)
    } catch (broken) {
        return []
    }
    if (!Array.isArray(read)) {
        return []
    }
    var out = []
    for (var i = 0; i < read.length && out.length < MOST_KEPT; i++) {
        var one = read[i]
        if (!one || typeof one.name !== "string" || !Array.isArray(one.picks)) {
            continue
        }
        var picks = one.picks.filter(soundPick)
        if (picks.length === 0) {
            continue
        }
        var order = soundOrder(one.order)
            ? one.order.map(function (by) { return { key: by.key, desc: !!by.desc } }) : defaultOrder()
        out.push({ name: one.name, picks: picks, order: order })
    }
    return out
}

function serialize(list) { return JSON.stringify(list) }

function has(list, name) {
    return list.some(function (one) { return one.name === name })
}

// The same name takes its place; a full list stays as it is.
function keep(list, entry) {
    if (has(list, entry.name)) {
        return list.map(function (one) { return one.name === entry.name ? entry : one })
    }
    return list.length < MOST_KEPT ? list.concat([entry]) : list
}

function drop(list, name) {
    return list.filter(function (one) { return one.name !== name })
}

// Whether a kept filter is what is set now.
function isSet(entry, picks, order) {
    return entry.picks.length === picks.length
        && entry.picks.every(function (pick) { return picked(picks, pick.kind, pick.value) })
        // By field: a model hands the keys on in another order.
        && entry.order.every(function (by, at) { return by.key === order[at].key && by.desc === order[at].desc })
}

// "1 Album", "1.500 Alben".
function albumCount(n) {
    return n === 1 ? Lang.t("1 Album", "1 album")
        : Lang.t("%1 Alben", "%1 albums").arg(Number(n).toLocaleString(Qt.locale(), "f", 0))
}
