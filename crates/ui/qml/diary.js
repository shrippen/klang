.pragma library

// "Listening history": the days asked for and what the list shows of the answer. The days are
// local (`Date`); the service puts into them what it knows.

/** How far back the history looks. */
var DAYS = 90

function seconds(date) { return Math.floor(date.getTime() / 1000) }

/** The last `DAYS` days up to that of `now`, newest first: [[from, to]]. */
function spans(now) {
    var out = []
    var at = function (back) { return seconds(new Date(now.getFullYear(), now.getMonth(), now.getDate() - back)) }
    for (var back = 0; back < DAYS; back++) {
        out.push([at(back), at(back - 1)])
    }
    return out
}

/** "Heute", "Gestern", else the date; `from` is the day's start. */
function dayName(from, now, locale, german) {
    var today = spans(now)
    if (from === today[0][0]) {
        return german ? "Heute" : "Today"
    }
    if (from === today[1][0]) {
        return german ? "Gestern" : "Yesterday"
    }
    return new Date(from * 1000).toLocaleDateString(locale, german ? "dddd, d. MMMM" : "dddd, d MMMM")
}

/** What stays the same of a run when the history is loaded again. */
function key(run) { return run.songs[0].at + " " + run.songs[0].id }

/** A song alone is its own row; an album or radio has a head, its songs below it while open. */
function folds(run) { return run.kind !== "song" }

/** The list's rows: [{type: "run"|"song", day, run, song}], indices into `days`; `song` is -1
 *  on a run's head. `open` holds the `key` of each open run. */
function rows(days, open) {
    var out = []
    days.forEach(function (day, d) {
        day.runs.forEach(function (run, r) {
            if (folds(run)) {
                out.push({ type: "run", day: d, run: r, song: -1 })
                if (!open[key(run)]) {
                    return
                }
            }
            songRows(run, d, r).forEach(function (row) { out.push(row) })
        })
    })
    return out
}

function songRows(run, day, at) {
    return run.songs.map(function (song, i) { return { type: "song", day: day, run: at, song: i } })
}

/** The songs of `day` as heard, oldest first: its runs come newest first. */
function heard(day) {
    var out = []
    for (var r = day.runs.length - 1; r >= 0; r--) {
        out = out.concat(day.runs[r].songs)
    }
    return out
}

/** Where the song `song` of run `run` stands in `heard(day)`. */
function place(day, run, song) {
    var before = 0
    for (var r = day.runs.length - 1; r > run; r--) {
        before += day.runs[r].songs.length
    }
    return before + song
}
