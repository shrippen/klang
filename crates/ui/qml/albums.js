.pragma library
.import "lang.js" as Lang

// What the album page says about an album ({year, genre, duration, songs} and, where the
// server says them, {types, compilation, originalYear, releaseYear, labels, version,
// genres, moods, discs}). What is missing is left out.

var COMPILATION = "Compilation"

// "EP · 1998 (reissue 2016) · Warp · Deluxe Edition · 22 min"
function facts(album) {
    var seconds = (album.songs || []).reduce(function (sum, song) { return sum + (song.duration || 0) }, 0)
    var length = seconds > 0 ? spell(seconds) : ""
    return joined([kinds(album), years(album), (album.labels || []).join(", "), album.version, length])
}

// "Ambient, Drone · calm": genres, then moods.
function tags(album) {
    var one = album.genre ? [album.genre] : []
    var genres = album.genres && album.genres.length > 0 ? album.genres : one
    return joined([genres.join(", "), (album.moods || []).join(", ")])
}

function joined(parts) {
    return parts.filter(function (part) { return !!part }).join(" · ")
}

// Tags often come in lower case ("album", "ep").
function kindName(type) {
    return type.toLowerCase() === "ep" ? "EP" : type.charAt(0).toUpperCase() + type.slice(1)
}

function kinds(album) {
    var names = (album.types || []).map(kindName)
    if (album.compilation && names.indexOf(COMPILATION) < 0) {
        names.push(COMPILATION)
    }
    return names.join(", ")
}

// "1998 (reissue 2016)": when it came out, and this release if later.
function years(album) {
    var first = album.originalYear || album.year || album.releaseYear
    if (!album.originalYear || !(album.releaseYear > album.originalYear)) {
        return first ? String(first) : ""
    }
    return Lang.t("%1 (Neuauflage %2)", "%1 (reissue %2)").arg(first).arg(album.releaseYear)
}

// "CD 2 · Live in Köln"
function discName(album, number) {
    var named = (album.discs || []).find(function (one) { return one.disc === number })
    return joined([Lang.t("CD %1", "Disc %1").arg(number), named ? named.title : ""])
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

// The album's artists, a link each: those its songs name if they are several, else the
// album's own one name.
function artists(album) {
    var named = new Map()
    ;(album.songs || []).forEach(function (song) {
        ;(song.albumArtists || []).forEach(function (who) { named.set(who.id || who.name, who) })
    })
    if (named.size > 1) {
        return Array.from(named.values())
    }
    return album.artist ? [{ id: album.artistId, name: album.artist }] : []
}

// "Symphony No. 5": the works a song belongs to; "" for none.
function work(song) { return joined(song.works || []) }

// Albums of one disc often carry no number.
function disc(song) { return song.disc || 1 }

function ids(songs) { return JSON.stringify(songs.map(function (song) { return song.id })) }
