.pragma library
.import "lang.js" as Lang
.import "albums.js" as Albums

// What the booklet of a song and the credits of an album list, from the songs' JSON. A row is {key, label, items}; an item
// is {text, kind, id}: `kind` says which page a tap opens ("artist", "album", "decade") and is
// "" where there is nothing to lead to.
var DECADE = 10

var roles = {
    composer: ["Komponist", "Composer"],
    lyricist: ["Texter", "Lyricist"],
    writer: ["Autor", "Writer"],
    producer: ["Produzent", "Producer"],
    performer: ["Interpret", "Performer"],
    arranger: ["Arrangeur", "Arranger"],
    conductor: ["Dirigent", "Conductor"],
    engineer: ["Toningenieur", "Engineer"],
    mixer: ["Mischung", "Mixer"],
    remixer: ["Remix", "Remixer"],
    djmixer: ["DJ-Mix", "DJ mixer"],
    director: ["Regie", "Director"]
}

function roleName(role) {
    var names = roles[String(role).toLowerCase()]
    return names ? Lang.t(names[0], names[1]) : role
}

function decadeOf(year) { return Math.floor(year / DECADE) * DECADE }

function decadeName(from) { return Lang.t("%1er", "%1s").arg(from) }

function people(list, kind) {
    return (list || []).map(function (who) {
        return { text: who.name, kind: who.id ? kind : "", id: who.id }
    })
}

function roleRow(role, items) {
    return { key: "role " + role, label: roleName(role), items: items }
}

function contributors(song) {
    var order = []
    var by = {}
    ;(song.contributors || []).forEach(function (c) {
        if (!by[c.role]) {
            by[c.role] = []
            order.push(c.role)
        }
        var item = people([c], "artist")[0]
        if (c.subRole) {
            item.text += " (" + c.subRole + ")"
        }
        by[c.role].push(item)
    })
    return order.map(function (role) { return roleRow(role, by[role]) })
}

// Who did what on these songs: a row per role, each person once, in the order first named.
// Behind a name its instruments and, if not on all songs, the track numbers:
// "Ada Quill (synth) (2, 5)".
function albumCredits(songs) {
    var roles = new Map()
    songs.forEach(function (song) {
        ;(song.contributors || []).forEach(function (c) {
            if (!roles.has(c.role)) {
                roles.set(c.role, new Map())
            }
            var named = roles.get(c.role)
            var key = c.id || c.name
            if (!named.has(key)) {
                named.set(key, { who: c, instruments: new Set(), songs: new Set() })
            }
            if (c.subRole) {
                named.get(key).instruments.add(c.subRole)
            }
            named.get(key).songs.add(song)
        })
    })
    var several = Albums.discs(songs)
    return Array.from(roles, function (role) {
        return roleRow(role[0], Array.from(role[1].values(), function (one) {
            return credit(one, songs.length, several)
        }))
    })
}

function credit(one, total, several) {
    var item = people([one.who], "artist")[0]
    if (one.instruments.size > 0) {
        item.text += " (" + Array.from(one.instruments).join(", ") + ")"
    }
    var on = Array.from(one.songs)
    // A song without a number cannot be told, and a part of the numbers would mislead.
    if (on.length === total || on.some(function (song) { return !song.track })) {
        return item
    }
    var numbers = on.map(function (song) {
        return several ? Albums.disc(song) + "-" + song.track : String(song.track)
    })
    item.text += " (" + numbers.join(", ") + ")"
    return item
}

// A row of names that lead nowhere.
function plain(texts) {
    return (texts || []).map(function (text) { return { text: text, kind: "", id: "" } })
}

// "2/4 · Andante con moto"
function movement(of) {
    var place = of.number ? String(of.number) + (of.count ? "/" + of.count : "") : ""
    return Albums.joined([place, of.name])
}

function rows(song) {
    if (!song) {
        return []
    }
    var out = [
        { key: "artists", label: Lang.t("Künstler", "Artists"), items: people(song.artists, "artist") },
        { key: "album", label: Lang.t("Album", "Album"),
          items: song.album ? [{ text: song.album, kind: song.albumId ? "album" : "", id: song.albumId }] : [] },
        { key: "works", label: Lang.t("Werk", "Work"), items: plain(song.works) },
        { key: "movements", label: Lang.t("Satz", "Movement"), items: plain((song.movements || []).map(movement)) },
        { key: "albumArtists", label: Lang.t("Albumkünstler", "Album artists"), items: people(song.albumArtists, "artist") }
    ]
    out = out.concat(contributors(song))
    if (song.year) {
        var from = decadeOf(song.year)
        out.push({ key: "year", label: Lang.t("Jahr", "Year"), items: [
            { text: String(song.year), kind: "", id: "" },
            { text: decadeName(from), kind: "decade", id: String(from) }
        ] })
    }
    var genres = song.genres && song.genres.length > 0 ? song.genres : (song.genre ? [song.genre] : [])
    out.push({ key: "genres", label: Lang.t("Genres", "Genres"),
               items: plain(genres) })
    return out.filter(function (row) { return row.items.length > 0 })
}
