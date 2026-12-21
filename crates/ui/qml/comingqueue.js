.pragma library

// What the page "Jetzt" reads from the app's `queue` ({playing, waits, entries}).

// The entry that plays or waits, or null.
function current(queue) {
    var found = (queue.entries || []).filter(function (entry) { return entry.key === queue.playing })
    return found.length > 0 ? found[0] : null
}

// The entries still to come; all of them when none plays.
function coming(queue) {
    var entries = queue.entries || []
    var at = entries.findIndex(function (entry) { return entry.key === queue.playing })
    return entries.slice(at + 1)
}

// Brings the ListModel in line with `entries`, touching only rows that differ: a new model
// would throw the list back to its top with every song.
function sync(model, entries) {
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
            model.insert(at, row(entry))
            return
        }
        if (from !== at) {
            model.move(from, at, 1)
        }
        model.setProperty(at, "broken", entry.broken)
        model.setProperty(at, "group", group(entry))
    })
}

// The group an entry is listed in: marked "next" or the rest.
function group(entry) {
    return entry.next === true ? "next" : "later"
}

function row(entry) {
    return { key: entry.key, broken: entry.broken, group: group(entry), title: entry.song.title,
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
