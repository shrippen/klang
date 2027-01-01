.pragma library

// What the page "Jetzt" reads from the app's `queue` ({playing, waits, entries}).

// The entry that plays or waits, or null.
function current(queue) {
    var found = (queue.entries || []).filter(function (entry) { return entry.key === queue.playing })
    return found.length > 0 ? found[0] : null
}

// Music is on: a song, or an internet radio that has not failed, and no pause.
function running(status) {
    var on = !!status.song || (!!status.onAir && status.onAir.state !== "failed")
    return on && status.paused !== true
}

// A mode's ambience or scene sounds; the queue, if there is one, waits under it.
function overQueue(status) {
    return status.scene === true || !!status.ambience
}

// Whether what is heard stays on as a mode opens (its `opens`, modes.yaml); under a mode,
// whether it comes back. `ShellWindow` acts on it, the modes tab says it.
function keeps(opens, status) {
    return opens === "queue" && (overQueue(status) ? !status.rests : running(status))
}

// Something waits behind an internet radio: leaving it leads there.
function waiting(queue) {
    return typeof queue.waits === "number" || coming(queue).length > 0
}

// `heard` while an internet radio is on.
function onStation(status, queue, entry) {
    return { entry: entry, scene: false, sounding: false, running: running(status), song: null,
             position: queue.waits || 0, length: entry ? entry.song.duration || 0 : 0, air: status.onAir,
             listened: status.position || 0 }
}

// The song that plays, or the one the silent queue waits at, from the app's `status` and
// `queue`: {entry, scene, sounding, running, song, position, length, air, listened}. While an
// internet radio is on (`air`, `status.onAir`) no song sounds: `position` stays where the
// queue waits, and what was heard of the station is `listened`, never a place in a song.
function heard(status, queue) {
    var entry = current(queue)
    if (status.onAir) {
        return onStation(status, queue, entry)
    }
    // A mode's voices still sing over the queue: it waits under them.
    var scene = !!status.song && typeof queue.waits === "number"
    var sounding = !!status.song && !scene
    var song = sounding ? status.song : (entry ? entry.song : null)
    return {
        entry: entry,
        scene: scene,
        sounding: sounding,
        running: running(status),
        song: song,
        position: sounding ? status.position || 0 : queue.waits || 0,
        length: sounding && status.length ? status.length : (song ? song.duration || 0 : 0),
        air: null,
        listened: 0
    }
}

// The entries still to come; all of them when none plays.
function coming(queue) {
    var entries = queue.entries || []
    var at = entries.findIndex(function (entry) { return entry.key === queue.playing })
    return entries.slice(at + 1)
}

// The entries before the one that plays or waits, newest first; none while none does.
function past(queue) {
    var entries = queue.entries || []
    var at = entries.findIndex(function (entry) { return entry.key === queue.playing })
    return entries.slice(0, Math.max(0, at)).reverse()
}

// Whether row i of `model` is `entries[i + shift]`, for all rows that have one.
function matches(model, entries, shift) {
    for (var i = Math.max(0, -shift); i < model.count; i++) {
        if (model.get(i).key !== entries[i + shift].key) {
            return false
        }
    }
    return true
}

// Whether `past` only has more at its top than `model` shows: a song or more went by.
function grew(model, entries) {
    var more = entries.length - model.count
    return model.count > 0 && more > 0 && matches(model, entries, more)
}

// Says on each row whether its entry, `entries[i + shift]`, cannot be played: with repeat all
// a song already gone by is marked so. Only the flag: no row moves.
function markBroken(model, entries, shift) {
    for (var i = Math.max(0, -shift); i < model.count; i++) {
        var broken = entries[i + shift].broken
        if (model.get(i).broken !== broken) {
            model.setProperty(i, "broken", broken)
        }
    }
}

// Brings the ListModel of `past` in line. It grows and shrinks at its top, so only that is
// touched; `sync` would take too long over thousands of rows.
function syncPast(model, entries) {
    var more = entries.length - model.count
    if (!matches(model, entries, more)) {
        model.clear()
        more = entries.length
    }
    if (more < 0) {
        model.remove(0, -more)
    } else if (more > 0) {
        // "again": no heading, as for songs that come again.
        model.insert(0, entries.slice(0, more).map(function (entry) { return row(entry, "again") }))
    }
    markBroken(model, entries, 0)
}

// The song ids of the person's queue in order, played, playing and to come; broken ones and
// the DJ's guests left out.
function savable(queue) {
    return (queue.entries || [])
        .filter(function (entry) { return !entry.broken && !entry.guest })
        .map(function (entry) { return entry.song.id })
}

// Brings the ListModel in line with `entries`, touching only rows that differ: a new model
// would throw the list back to its top with every song.
function sync(model, entries) {
    var groups = grouped(entries)
    // A set: a list of thousands of keys looked through for every row takes a second.
    var keys = new Set(entries.map(function (entry) { return entry.key }))
    for (var i = model.count - 1; i >= 0; i--) {
        if (!keys.has(model.get(i).key)) {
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
    return { key: entry.key, songId: entry.song.id, broken: entry.broken, group: group, title: entry.song.title,
             artist: entry.song.artist, duration: entry.song.duration || 0,
             guest: entry.guest || "", starred: !!entry.song.starred }
}
