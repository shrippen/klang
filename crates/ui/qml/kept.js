.pragma library

// The stations kept, rows of `KlangApp.kept`: `id` is the station's now, `kept` what it is
// kept under, `ids` every one it was known by.

// Whether `row` is the station `id`: one that plays may go by an id from before.
function names(row, id) {
    return row.id === id || (row.ids || []).indexOf(id) >= 0
}

function find(rows, id) {
    return rows.filter(function (row) { return names(row, id) })[0] || null
}

// S alone: "act", "held" while it stays down (so one press drops one), "" for another key.
function sKey(event) {
    if (event.key !== Qt.Key_S || event.modifiers) {
        return ""
    }
    return event.isAutoRepeat ? "held" : "act"
}

// Keeps the station `id`, or drops it where it is kept.
function toggle(app, rows, id) {
    var row = find(rows, id)
    if (row) {
        app.dropStation(row.kept)
        return
    }
    app.keepStation(id)
}
