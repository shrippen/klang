.pragma library

// The stations kept, rows of `KlangApp.kept`: `id` is the station's now, `kept` what it is
// kept under, `ids` every one it was known by.

// Whether `row` is the station `id`: one that plays may go by the id it is kept under,
// which the list may no longer have for it.
function names(row, id) {
    return row.id === id || row.kept === id || (row.ids || []).indexOf(id) >= 0
}

function find(rows, id) {
    return rows.filter(function (row) { return names(row, id) })[0] || null
}

// Whether an entry is kept under `kept`.
function holds(rows, kept) {
    return rows.some(function (row) { return row.kept === kept })
}

// Whether this is a key held down on a button, which clicks over and over then.
function clicksAgain(event) {
    var clicks = [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter]
    return event.isAutoRepeat && clicks.indexOf(event.key) >= 0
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
