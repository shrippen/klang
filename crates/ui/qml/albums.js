.pragma library

// What the album page says about an album ({year, genre, duration, songs}).

// "1998, Jazz, 22 min"; what is missing is left out.
function facts(album) {
    var seconds = (album.songs || []).reduce(function (sum, song) { return sum + (song.duration || 0) }, 0)
    var length = seconds > 0 ? spell(seconds) : ""
    return [album.year, album.genre, length].filter(function (fact) { return !!fact }).join(", ")
}

function spell(seconds) {
    var minutes = Math.max(1, Math.round(seconds / 60))
    if (minutes < 60) {
        return minutes + " min"
    }
    return Math.floor(minutes / 60) + " h " + (minutes % 60) + " min"
}

// Whether the songs lie on more than one disc: only then the discs are named.
function discs(songs) {
    var first = songs.length > 0 ? disc(songs[0]) : 1
    return songs.some(function (song) { return disc(song) !== first })
}

// Albums of one disc often carry no number.
function disc(song) { return song.disc || 1 }

function ids(songs) { return JSON.stringify(songs.map(function (song) { return song.id })) }
