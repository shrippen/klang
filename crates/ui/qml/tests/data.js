.pragma library

// Data the single-mode tests share.

// A catalog of `n` songs `prefix0..`, each `duration` s long, unheard, spread over the field.
function songs(prefix, n, duration) {
    var out = []
    for (var i = 0; i < n; i++) {
        out.push({ id: prefix + i, title: "Title " + prefix + i, artist: "X", duration: duration || 200,
                   energy: (i + 1) / (n + 1), valence: (n - i) / (n + 1), bpm: 100, plays: 0 })
    }
    return JSON.stringify(out)
}
