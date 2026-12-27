.pragma library

// Colours made from others, or from a song.

function between(a, b, share) {
    return a + (b - a) * share
}

// The colour `share` (0..1) of the way from `from` to `to`, opaque.
function mix(from, to, share) {
    return Qt.rgba(between(from.r, to.r, share), between(from.g, to.g, share), between(from.b, to.b, share), 1)
}

// The same, and the alpha goes along.
function blend(from, to, share) {
    return Qt.rgba(between(from.r, to.r, share), between(from.g, to.g, share), between(from.b, to.b, share),
                   between(from.a, to.a, share))
}

// A hue (0..1) from a song's id, so a song keeps its colour.
function hueOf(id) {
    var h = 0
    for (var i = 0; i < id.length; i++) {
        h = (h * 31 + id.charCodeAt(i)) % 360
    }
    return h / 360
}
