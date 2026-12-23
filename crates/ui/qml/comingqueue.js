.pragma library

// What the page "Jetzt" reads from the app's `queue` ({playing, waits, entries}).

// The entry that plays or waits, or null.
function current(queue) {
    var found = (queue.entries || []).filter(function (entry) { return entry.key === queue.playing })
    return found.length > 0 ? found[0] : null
}

// The song that plays, or the one the silent queue waits at, from the app's `status` and
// `queue`: {entry, scene, sounding, running, song, position, length}.
function heard(status, queue) {
    var entry = current(queue)
    // A mode's voices still sing over the queue: it waits under them.
    var scene = !!status.song && typeof queue.waits === "number"
    var sounding = !!status.song && !scene
    var song = sounding ? status.song : (entry ? entry.song : null)
    return {
        entry: entry,
        scene: scene,
        sounding: sounding,
        running: !!status.song && status.paused !== true,
        song: song,
        position: sounding ? status.position || 0 : queue.waits || 0,
        length: sounding && status.length ? status.length : (song ? song.duration || 0 : 0)
    }
}

// The entries still to come; all of them when none plays.
function coming(queue) {
    var entries = queue.entries || []
    var at = entries.findIndex(function (entry) { return entry.key === queue.playing })
    return entries.slice(at + 1)
}

// The song ids of the whole queue in order, played, playing and to come; broken ones left out.
function savable(queue) {
    return (queue.entries || [])
        .filter(function (entry) { return !entry.broken })
        .map(function (entry) { return entry.song.id })
}

// Brings the ListModel in line with `entries`, touching only rows that differ: a new model
// would throw the list back to its top with every song.
function sync(model, entries) {
    var groups = grouped(entries)
    var keys = entries.map(function (entry) { return entry.key })
    for (var i = model.count - 1; i >= 0; i--) {
        if (keys.indexOf(model.get(i).key) < 0) {
            model.remove(i)
        }
    }
    entries.forEach(function (entry, at) {
        var from = at
        while (from < model.count && model.get(from).key !== entry.key) {
            from++
        }
        if (from === model.count) {
            model.insert(at, row(entry, groups[at]))
            return
        }
        if (from !== at) {
            model.move(from, at, 1)
        }
        model.setProperty(at, "broken", entry.broken)
        model.setProperty(at, "group", groups[at])
    })
}

// The group each entry is listed in: the marked ones "next", those after them "later".
// After going back, songs before the marked ones are "again", listed without a heading:
// [z] a x y b  ->  again, next, next, later.
function grouped(entries) {
    var first = entries.findIndex(function (entry) { return entry.next === true })
    return entries.map(function (entry, at) {
        if (entry.next === true) {
            return "next"
        }
        return first >= 0 && at < first ? "again" : "later"
    })
}

function row(entry, group) {
    return { key: entry.key, broken: entry.broken, group: group, title: entry.song.title,
             artist: entry.song.artist, duration: entry.song.duration || 0 }
}

// "4:08"; an hour and more "1:02:03".
function clock(seconds) {
    var whole = Math.max(0, Math.floor(seconds || 0))
    var two = function (n) { return String(n).padStart(2, "0") }
    var minutes = Math.floor(whole / 60)
    if (minutes < 60) {
        return minutes + ":" + two(whole % 60)
    }
    return Math.floor(minutes / 60) + ":" + two(minutes % 60) + ":" + two(whole % 60)
}
