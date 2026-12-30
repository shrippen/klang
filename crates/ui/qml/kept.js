.pragma library

// The stations kept, rows of `KlangApp.kept`: `id` is the station's now, `kept` what it is
// kept under.

function find(rows, id) {
    return rows.filter(function (row) { return row.id === id })[0] || null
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
