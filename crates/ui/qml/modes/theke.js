.pragma library
.import "theke-lines.js" as Words

// The talk at the counter: which line fits the facts, and which answers one can give. The
// page carries the answers out.
//
//   facts ──▶ remarks ──▶ speak(situation)   her line
//         └─▶ answers(topic) [{text, act, arg}], six at most
//
// facts: {lang, hour, today, song, title, artist, year, plays, starred, album, days (since the
// album was last heard), paused, waits, next, begun, people, undo, sleeping, records, hits,
// albums, paging (which part of a long list), laterCount, ready, trouble, noteable}. A fact that is not known is left out.

var Topic = { Home: "home", More: "more", Picks: "picks", Offer: "offer", People: "people", Albums: "albums",
              Begun: "begun", After: "after", Later: "later", Hits: "hits", Empty: "empty" }
var Way = { Calmer: -1, Harder: 1 }

var MAX_ANSWERS = 6
// So often heard that she may say so.
var OFTEN = 10
var LONG_DAYS = 180
var OLD_BEFORE = 1980
var NIGHT_FROM = 23
var NIGHT_TO = 5
var MORNING_TO = 10
// How far up or down the energy (0..1) a song must lie to count as calmer or harder.
var ENERGY_STEP = 0.08
var DAY_MS = 86400000
var MONTH_DAYS = 30

// ---- her lines ---------------------------------------------------------------------------

function capital(text) { return text.charAt(0).toUpperCase() + text.slice(1) }

function count(n, lang) { return Words.numbers[lang][n] || String(n) }

// "Vierzehnmal", "Fourteen times".
function times(n, lang) {
    if (lang === "de") {
        // Figures take a hyphen: "142-mal".
        return Words.numbers.de[n] ? capital(count(n, lang)) + "mal" : n + "-mal"
    }
    return n === 1 ? "Once" : capital(count(n, lang)) + " times"
}

// The year it was last heard, only when that is not this year.
function since(facts) {
    if (!(facts.days >= LONG_DAYS)) {
        return ""
    }
    var today = facts.today || new Date()
    var then = new Date(today.getTime() - facts.days * DAY_MS).getFullYear()
    return then < today.getFullYear() ? String(then) : ""
}

function filled(facts) {
    var lang = facts.lang
    var values = Object.assign({}, facts)
    values.times = facts.plays > 1 ? times(facts.plays, lang) : ""
    values.since = since(facts)
    values.months = facts.days >= LONG_DAYS ? count(Math.floor(facts.days / MONTH_DAYS), lang) : ""
    return values
}

function fill(line, values) {
    var missing = false
    var out = line.replace(/\{([a-z]+)\}/g, function (all, name, at) {
        var value = values[name]
        if (value === undefined || value === null || value === "") {
            missing = true
            return ""
        }
        // A number word may begin the sentence; titles and names stay as they are.
        return name === "months" && at === 0 ? capital(value) : value
    })
    return missing ? "" : out
}

function hash(text) {
    var h = 2166136261
    for (var i = 0; i < text.length; i++) {
        h = Math.imul(h ^ text.charCodeAt(i), 16777619)
    }
    return h >>> 0
}

// One line for `situation`, chosen by the song and the visit; `memory` keeps the last one of
// each situation so that it does not come twice in a row. "" when the facts fit none.
function speak(situation, facts, visit, memory) {
    var values = filled(facts)
    var fitting = (Words.her[facts.lang][situation] || []).map(function (l) { return fill(l, values) })
        .filter(function (l) { return l !== "" })
    if (fitting.length === 0) {
        return ""
    }
    var at = hash(situation + (facts.title || "") + visit) % fitting.length
    if (fitting[at] === memory[situation]) {
        at = (at + 1) % fitting.length
    }
    memory[situation] = fitting[at]
    return fitting[at]
}

// What there is to say about the song on.
function remarks(facts) {
    if (facts.paused) {
        return ["paused"]
    }
    var out = []
    if (facts.days >= LONG_DAYS) {
        out.push(since(facts) !== "" ? "longAgo" : "longMonths")
    }
    if (facts.plays >= OFTEN) {
        out.push("often")
    }
    if (facts.plays === 0) {
        out.push("fresh")
    }
    if (facts.starred) {
        out.push("starred")
    }
    if (facts.year > 0 && facts.year < OLD_BEFORE) {
        out.push("old")
    }
    if (facts.hour >= NIGHT_FROM || facts.hour < NIGHT_TO) {
        out.push("night")
    } else if (facts.hour < MORNING_TO) {
        out.push("morning")
    }
    return out.length > 0 ? out : ["plain"]
}

function remark(facts, visit, memory) {
    var fitting = remarks(facts)
    return speak(fitting[hash((facts.title || "") + visit) % fitting.length], facts, visit, memory)
}

// ---- the answers -------------------------------------------------------------------------

function answer(lang, act, arg, key, values) {
    return { act: act, arg: arg === undefined ? null : arg, text: fill(Words.you[lang][key || act], values || {}) }
}

function who(person, lang) {
    var instrument = (person.instrument || "").toLowerCase()
    if (instrument.indexOf("vocal") >= 0) {
        return answer(lang, "who", person, "sings")
    }
    var known = Words.instruments[lang][instrument]
    if (known) {
        return answer(lang, "who", person, "plays", { instrument: known })
    }
    if (person.role === "composer") {
        return answer(lang, "who", person, "wrote")
    }
    if (person.role === "producer") {
        return answer(lang, "who", person, "produced")
    }
    return answer(lang, "who", person, "who", { person: person.name })
}

function ask(person, lang) { return who(person, lang).text }

// Who had a hand in the song: instruments first, then the composer, then its artists.
function people(song) {
    var made = song.contributors || []
    var rank = function (c) { return c.subRole ? 0 : c.role === "composer" ? 1 : 2 }
    // By rank, in the server's order within one.
    var all = made.map(function (c, i) { return { c: c, i: i } })
        .sort(function (a, b) { return rank(a.c) - rank(b.c) || a.i - b.i })
        .map(function (one) { return one.c })
        .map(function (c) { return { id: c.id, name: c.name, role: c.role, instrument: c.subRole } })
        .concat((song.artists || []).map(function (a) { return { id: a.id, name: a.name } }))
    return all.filter(function (p, i) {
        return p.id && all.findIndex(function (o) { return o.id === p.id }) === i
    })
}

function quietHome(facts, a) {
    var out = []
    if (facts.waits) {
        out.push(a("resume"))
    }
    out.push(a("picks"))
    if ((facts.begun || []).length > 0) {
        out.push(a("begun"))
    }
    out.push(a("surprise"))
    if (facts.laterCount > 0) {
        out.push(a("later"))
    }
    return out
}

function home(facts, a) {
    if (!facts.ready && facts.ready !== undefined) {
        return facts.trouble ? [a("retry"), a("settings")] : []
    }
    if (!facts.song) {
        return quietHome(facts, a)
    }
    var out = facts.paused ? [a("resume"), a("calmer")] : [a("calmer"), a("harder")]
    var begun = (facts.begun || []).length > 0
    var third = facts.undo ? a("undo") : begun ? a("begun") : null
    if (third) {
        out.push(third)
    }
    out.push(a("picks"))
    if ((facts.people || []).length > 0) {
        out.push(facts.people.length === 1 ? who(facts.people[0], facts.lang) : a("people"))
    }
    if (!third) {
        out.push(a("after"))
    }
    return out.slice(0, MAX_ANSWERS - 1).concat(a("more"))
}

function more(facts, a) {
    var out = [a("after")]
    if ((facts.begun || []).length > 0 && facts.undo) {
        out.push(a("begun"))
    }
    if (facts.laterCount > 0) {
        out.push(a("later"))
    }
    if (facts.noteable) {
        out.push(a("note"))
    }
    if (facts.song) {
        out.push(facts.sleeping ? a("wake") : a("sleep"))
    }
    out.push(a("back"))
    return out.slice(-MAX_ANSWERS)
}

// A list of things to take, then the way back; a long one comes in parts, round and round.
function listed(items, one, facts, way) {
    if (items.length < MAX_ANSWERS) {
        return items.map(one).concat(way)
    }
    var each = MAX_ANSWERS - 2
    var from = (facts.paging || 0) % Math.ceil(items.length / each) * each
    var further = answer(facts.lang, "further")
    return items.slice(from, from + each).map(one).concat(further, way)
}

// Those who would be asked about in the same words are told apart by name.
function apart(asked) {
    var seen = {}
    asked.forEach(function (a) { seen[a.text] = (seen[a.text] || 0) + 1 })
    return asked.map(function (a) {
        return seen[a.text] > 1 ? Object.assign({}, a, { text: a.text + " (" + a.arg.name + ")" }) : a
    })
}

// The answers that are things to take: records, people, places, hits; null for other topics.
function lists(topic, facts, a) {
    var lang = facts.lang
    var record = function (r) { return answer(lang, "pick", r, "record", { name: r.name, artist: r.artist }) }
    switch (topic) {
    case Topic.Picks:
        return listed(facts.records || [], record, facts, a("back"))
    case Topic.Later:
        return listed(facts.later || [], record, facts, a("back"))
    case Topic.Albums:
        return listed(facts.albums || [], function (r) { return { act: "pick", arg: r, text: r.name } }, facts, a("back"))
    case Topic.People:
        return listed(apart((facts.people || []).map(function (p) { return who(p, lang) })),
                      function (one) { return one }, facts, a("back"))
    case Topic.Begun:
        return listed(facts.begun || [], function (b) {
            return answer(lang, "takeUp", b, "place", { name: b.name, time: b.time })
        }, facts, a("back"))
    case Topic.Hits:
        return listed(facts.hits || [], function (h) { return hit(h, lang) }, facts, a("back", "none"))
    }
    return null
}

function hit(one, lang) {
    if (one.kind === "artist") {
        return answer(lang, "hit", one, "artistHit", { name: one.name })
    }
    return answer(lang, "hit", one, "record", { name: one.name, artist: one.artist })
}

function answers(topic, facts) {
    var a = function (act, key) { return answer(facts.lang, act, null, key) }
    switch (topic) {
    case Topic.More:
        return more(facts, a)
    case Topic.Offer:
        return [a("now"), a("then"), a("other"), a("drop")]
    case Topic.After:
        return [a("fine"), a("skip"), a("calmer"), a("harder"), a("back")]
    case Topic.Empty:
        return [a("retry"), a("settings"), a("back")]
    }
    return lists(topic, facts, a) || home(facts, a)
}

// ---- calmer, harder ----------------------------------------------------------------------

// Of the songs `near` a mood (nearest first) those calmer or harder than `energy`: their ids.
function offers(near, catalog, energy, way) {
    var known = {}
    catalog.forEach(function (s) { known[s.id] = s.energy })
    return near.map(function (n) { return n.id }).filter(function (id) {
        return known[id] !== undefined && known[id] !== null && (known[id] - energy) * way >= ENERGY_STEP
    })
}
