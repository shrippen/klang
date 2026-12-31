.pragma library

// Finding a song in a list: by its id, or by how near it is. And what a tap on one plays.

// A tap on the song at `at` of `songs`: the list from there, or, with the setting
// `tap-plays-one`, only that song. Either way alike songs follow.
function tap(app, songs, at) {
    var one = JSON.parse(app.settings)["tap-plays-one"] === true
    var played = one ? [songs[at]] : songs
    var ids = played.map(function (song) { return song.id })
    app.playFrom(JSON.stringify(ids), one ? 0 : at, "next", "welcome")
}

// The song `id` of `list`, or null.
function byId(list, id) {
    for (var i = 0; i < list.length; i++) {
        if (list[i].id === id) {
            return list[i]
        }
    }
    return null
}

// The song of `list` with the smallest `distance(song, index)` below `reach`, or null; e.g.
// the dot under the pointer. Of equals the first.
function closest(list, reach, distance) {
    var best = null
    var bestD = reach
    for (var i = 0; i < list.length; i++) {
        var d = distance(list[i], i)
        if (d < bestD) {
            best = list[i]
            bestD = d
        }
    }
    return best
}
