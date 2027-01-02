.pragma library
.import "lang.js" as Lang

// The rules of a smart playlist, as the editor shows them. A rule as klang has it:
//   {field: "year", op: "range", value: 1990, to: 1999}
// A row of the editor holds every kind of value side by side, so that its controls keep
// theirs while the field stays:
//   {field, op, text, number, end, flag}

var KIND = { genre: "genre", text: "text", flag: "flag", year: "year", stars: "stars",
             days: "days", count: "count", bpm: "bpm" }

var FIELDS = [
    { id: "genre", de: "Genre", en: "Genre", kind: KIND.genre, ops: ["is", "isNot"] },
    { id: "year", de: "Jahr", en: "Year", kind: KIND.year, ops: ["atLeast", "atMost", "range"] },
    { id: "artist", de: "Interpret", en: "Artist", kind: KIND.text, ops: ["contains", "is"] },
    { id: "album", de: "Album", en: "Album", kind: KIND.text, ops: ["contains", "is"] },
    { id: "title", de: "Titel", en: "Title", kind: KIND.text, ops: ["contains"] },
    { id: "loved", de: "Favorit", en: "Favourite", kind: KIND.flag, ops: ["is"] },
    { id: "stars", de: "Sterne", en: "Stars", kind: KIND.stars, ops: ["atLeast"] },
    { id: "lastPlayed", de: "Zuletzt gehört", en: "Last heard", kind: KIND.days, ops: ["notInTheLast", "inTheLast"] },
    { id: "playCount", de: "Wie oft gehört", en: "Times heard", kind: KIND.count, ops: ["moreThan", "lessThan"] },
    { id: "added", de: "Hinzugefügt", en: "Added", kind: KIND.days, ops: ["inTheLast"] },
    { id: "bpm", de: "Tempo (BPM)", en: "Tempo (BPM)", kind: KIND.bpm, ops: ["atLeast", "atMost", "range"] }
]

var OPS = {
    is: { de: "ist", en: "is" },
    isNot: { de: "ist nicht", en: "is not" },
    contains: { de: "enthält", en: "contains" },
    range: { de: "von … bis", en: "from … to" },
    atLeast: { de: "mindestens", en: "at least" },
    atMost: { de: "höchstens", en: "at most" },
    moreThan: { de: "öfter als", en: "more than" },
    lessThan: { de: "seltener als", en: "less than" },
    // "within 1 day", "within 30 days": the words fit any number beside them.
    inTheLast: { de: "innerhalb von", en: "within" },
    notInTheLast: { de: "nicht innerhalb von", en: "not within" }
}

var SORTS = [
    { id: "title", de: "Titel", en: "Title" },
    { id: "artist", de: "Interpret", en: "Artist" },
    { id: "album", de: "Album", en: "Album" },
    { id: "year", de: "Jahr", en: "Year" },
    { id: "random", de: "Zufall", en: "Random" },
    { id: "playCount", de: "Wie oft gehört", en: "Times heard" },
    { id: "lastPlayed", de: "Zuletzt gehört", en: "Last heard" },
    { id: "added", de: "Hinzugefügt", en: "Added" },
    { id: "stars", de: "Sterne", en: "Stars" },
    { id: "bpm", de: "Tempo (BPM)", en: "Tempo (BPM)" }
]

var FIRST_YEAR = 1990
var LAST_HEARD_DAYS = 365
var NEW_DAYS = 30
var PLAYS = 5
var STARS = 4
var MOST_STARS = 5
// What a number field holds at most (an int).
var MOST = 2147483647
var SLOW_BPM = 90
var FAST_BPM = 120

function named(list, id) { return list.find(function (one) { return one.id === id }) }
function label(one) { return Lang.t(one.de, one.en) }
function kindOf(field) { return named(FIELDS, field).kind }

// The value a field starts with.
function startNumber(field, year) {
    switch (kindOf(field)) {
    case KIND.year: return Math.min(FIRST_YEAR, year)
    case KIND.days: return field === "added" ? NEW_DAYS : LAST_HEARD_DAYS
    case KIND.count: return PLAYS
    case KIND.stars: return STARS
    case KIND.bpm: return SLOW_BPM
    default: return 0
    }
}

function blankRow(field, year) {
    var kind = kindOf(field)
    var end = kind === KIND.bpm ? FAST_BPM : year
    return { field: field, op: named(FIELDS, field).ops[0], text: "",
             number: startNumber(field, year), end: end, flag: true }
}

function rowOf(rule, year) {
    var row = blankRow(rule.field, year)
    row.op = rule.op
    if (typeof rule.value === "string") {
        row.text = rule.value
    } else if (typeof rule.value === "boolean") {
        row.flag = rule.value
    } else {
        row.number = rule.value
    }
    if (rule.to !== undefined && rule.to !== null) {
        row.end = rule.to
    }
    return row
}

function ruleOf(row) {
    var kind = kindOf(row.field)
    var value = kind === KIND.genre || kind === KIND.text ? row.text.trim()
        : kind === KIND.flag ? row.flag : row.number
    var rule = { field: row.field, op: row.op, value: value }
    if (row.op === "range") {
        rule.to = row.end
    }
    return rule
}

// The smallest number a comparison takes: "more than 0" holds songs, "less than 0" none.
function least(field, op) { return kindOf(field) === KIND.count && op === "moreThan" ? 0 : 1 }

function complete(rule) {
    if (typeof rule.value === "string") {
        return rule.value !== ""
    }
    return rule.op !== "range" || rule.to >= rule.value
}

// ---- the rules in words -------------------------------------------------------------

function quoted(text) { return Lang.t("„%1“", "“%1”").arg(text) }

function heard(rule) {
    if (rule.op === "inTheLast") {
        return Lang.t("%1 gehört", "heard %1").arg(lately(rule.value))
    }
    return Lang.t("%1 nicht gehört", "not heard %1").arg(lately(rule.value))
}

// "in the last 30 days", of one day "within the last day".
function lately(days) {
    return days === 1 ? Lang.t("innerhalb eines Tages", "within the last day")
        : Lang.t("in den letzten %1 Tagen", "in the last %1 days").arg(days)
}

function numbered(rule) {
    var name = label(named(FIELDS, rule.field))
    if (rule.op === "range") {
        return Lang.t("%1 von %2 bis %3", "%1 from %2 to %3").arg(name).arg(rule.value).arg(rule.to)
    }
    return name + " " + label(OPS[rule.op]) + " " + rule.value
}

function phrase(rule) {
    switch (rule.field) {
    case "loved": return rule.value ? Lang.t("Favorit", "a favourite") : Lang.t("kein Favorit", "not a favourite")
    case "stars": return Lang.t("mindestens ", "at least ") + Lang.count(rule.value, Lang.t("Stern", "star"), Lang.t("Sterne", "stars"))
    case "lastPlayed": return heard(rule)
    case "added": return Lang.t("%1 hinzugefügt", "added %1").arg(lately(rule.value))
    case "playCount":
        var times = Lang.t(rule.value + "-mal", Lang.count(rule.value, "time", "times"))
        return rule.op === "moreThan" ? Lang.t("öfter als %1 gehört", "heard more than %1").arg(times)
            : Lang.t("seltener als %1 gehört", "heard less than %1").arg(times)
    }
    if (typeof rule.value === "string") {
        return label(named(FIELDS, rule.field)) + " " + label(OPS[rule.op]) + " " + quoted(rule.value)
    }
    return numbered(rule)
}

// "Songs: Genre is “Jazz” and Year at least 1990. At most 50, sorted by Random."
function sentence(rules) {
    var parts = rules.conditions.filter(complete).map(phrase)
    if (parts.length === 0) {
        return ""
    }
    var join = rules.match === "any" ? Lang.t(" oder ", " or ") : Lang.t(" und ", " and ")
    var order = rules.sort === "random" ? Lang.t("in zufälliger Reihenfolge", "in random order")
        : Lang.t("sortiert nach %1, %2", "sorted by %1, %2")
            .arg(label(named(SORTS, rules.sort)))
            .arg(rules.order === "desc" ? Lang.t("absteigend", "descending") : Lang.t("aufsteigend", "ascending"))
    var most = rules.limit ? Lang.t("Höchstens %1 Songs, ", "At most %1 songs, ").arg(rules.limit) : Lang.t("Alle passenden Songs, ", "All matching songs, ")
    return Lang.t("Songs: ", "Songs: ") + parts.join(join) + ". " + most + order + "."
}
