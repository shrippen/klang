.pragma library

// Finding a song in a list: by its id, or by how near it is.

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
