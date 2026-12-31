.pragma library

// "Looking back": what the page draws, worked out from `heard`. Days and hours are local
// (`Date`); the service only says when.

var HOUR_S = 3600
var MONTH_DAYS = 30
/** Steps of the calendar above "nothing". */
var LEVELS = 4

function seconds(date) { return Math.floor(date.getTime() / 1000) }

/** `name`: "month" (30 days), "year", "last" (the year before) or "all": {from, to}. */
function span(name, now) {
    var year = now.getFullYear()
    var until = seconds(now) + 1
    switch (name) {
    case "month": return { from: seconds(new Date(year, now.getMonth(), now.getDate() - MONTH_DAYS + 1)), to: until }
    case "year": return { from: seconds(new Date(year, 0, 1)), to: until }
    case "last": return { from: seconds(new Date(year - 1, 0, 1)), to: seconds(new Date(year, 0, 1)) }
    default: return { from: 0, to: until }
    }
}

/** The day (of the current connection) whose "On this day" `app.onDay` holds, for a page made anew. */
var recalled = { app: null, key: "" }

/** How far "On this day" looks back. */
var YEARS = 20

/** The calendar day of `now` in each earlier year, newest first: [[from, to]]. A year
 *  without 29 February has none on that day; its leap days join the 28th of a year without
 *  one, so that they come round every year. */
function sameDay(now) {
    var month = now.getMonth()
    var day = now.getDate()
    var leapJoins = month === 1 && day === 28 && new Date(now.getFullYear(), 1, 29).getMonth() !== 1
    var spans = []
    for (var year = now.getFullYear() - 1; year >= now.getFullYear() - YEARS; year--) {
        var from = new Date(year, month, day)
        if (from.getMonth() !== month) {
            continue
        }
        var leapDay = leapJoins && new Date(year, 1, 29).getMonth() === 1
        var to = new Date(year, month, day + (leapDay ? 2 : 1))
        spans.push([seconds(from), seconds(to)])
    }
    return spans
}

function isoDay(date) {
    var two = function (n) { return (n < 10 ? "0" : "") + n }
    return date.getFullYear() + "-" + two(date.getMonth() + 1) + "-" + two(date.getDate())
}

/** {total, days: {iso: seconds}, hoursOfDay: [24 × seconds]}. */
function sums(hours) {
    var out = { total: 0, days: {}, hoursOfDay: [] }
    for (var h = 0; h < 24; h++) {
        out.hoursOfDay.push(0)
    }
    hours.forEach(function (hour) {
        var date = new Date(hour.at * 1000)
        var day = isoDay(date)
        out.total += hour.seconds
        out.days[day] = (out.days[day] || 0) + hour.seconds
        out.hoursOfDay[date.getHours()] += hour.seconds
    })
    return out
}

/** The index of the largest value; -1 if all are nothing. */
function most(values) {
    var best = -1
    values.forEach(function (value, i) {
        if (value > 0 && (best < 0 || value > values[best])) {
            best = i
        }
    })
    return best
}

/** The calendar's step of a day: 1 to `LEVELS`, in shares of the fullest day. */
function levels(days, fullest) {
    var out = {}
    Object.keys(days).forEach(function (day) {
        out[day] = Math.max(1, Math.ceil(LEVELS * days[day] / fullest))
    })
    return out
}

/** {number, unit}: minutes under an hour, else hours, with a decimal below ten. */
function measure(secs, german) {
    var minutes = secs < HOUR_S
    var n = minutes ? Math.round(secs / 60)
        : (secs >= 10 * HOUR_S ? Math.round(secs / HOUR_S) : Math.round(secs * 10 / HOUR_S) / 10)
    var number = german ? String(n).replace(".", ",") : String(n)
    var unit = minutes
        ? (german ? (n === 1 ? "Minute" : "Minuten") : (n === 1 ? "minute" : "minutes"))
        : (german ? (n === 1 ? "Stunde" : "Stunden") : (n === 1 ? "hour" : "hours"))
    return { number: number, unit: unit }
}

function amount(secs, german) {
    var m = measure(secs, german)
    return m.number + " " + m.unit
}

/** Monday of the week of `date`, at noon (a change of summer time never moves the day). */
function monday(date) {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate() - (date.getDay() + 6) % 7, 12)
}

/** The columns from the week of `first` to the week of `last`. */
function weeks(first, last) {
    var weekMs = 7 * 24 * HOUR_S * 1000
    return Math.max(1, Math.round((monday(last) - monday(first)) / weekMs) + 1)
}

/** The calendar in rows of at most `perRow` weeks, oldest first: [{end, weeks}]. */
function rows(first, last, perRow) {
    var out = []
    var left = weeks(first, last)
    var end = last
    while (left > 0) {
        var n = Math.min(left, perRow)
        out.unshift({ end: end, weeks: n })
        left -= n
        // The Sunday before this row.
        var from = monday(end)
        end = new Date(from.getFullYear(), from.getMonth(), from.getDate() - 7 * (n - 1) - 1, 12)
    }
    return out
}

/** The start page's sentence about the last 30 days; "" with nothing heard. */
function sentence(heard, german) {
    var total = sums(heard.hours).total
    if (total <= 0) {
        return ""
    }
    var words = amount(total, german) + (german ? " in " + MONTH_DAYS + " Tagen" : " in " + MONTH_DAYS + " days")
    var artist = heard.artists[0]
    return artist ? words + (german ? ", am meisten " : ", most of all ") + artist.name : words
}

/** The question before klang signs in over http to read what was heard. */
function plainAsk(address, german) {
    return german
        ? "Dein Navidrome (" + address + ") ist nur über http erreichbar. Um zu lesen, was du gehört hast, meldet klang sich dort eigens an, auch von selbst, etwa beim Start, und schickt dabei dein Passwort unverschlüsselt. Wer in deinem Netz mitliest, kann es sehen. Das Ja gilt für Hörverlauf, Rückblick, Startseite, das Nachsehen vor dem Nachmelden und Playlists nach Regeln."
        : "Your Navidrome (" + address + ") is reached over http only. To read what you heard, klang signs in there separately, also on its own, at its start for one, and sends your password unencrypted. Anyone listening in your network can read it. The yes covers the listening history, looking back, the start page, the look before a play is reported again, and playlists by rules."
}
