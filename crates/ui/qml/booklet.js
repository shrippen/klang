.pragma library
.import "lang.js" as Lang

// What the booklet of a song lists, from the song's JSON. A row is {key, label, items}; an item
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
    return order.map(function (role) {
        return { key: "role " + role, label: roleName(role), items: by[role] }
    })
}

function rows(song) {
    if (!song) {
        return []
    }
    var out = [
        { key: "artists", label: Lang.t("Künstler", "Artists"), items: people(song.artists, "artist") },
        { key: "album", label: Lang.t("Album", "Album"),
          items: song.album ? [{ text: song.album, kind: song.albumId ? "album" : "", id: song.albumId }] : [] },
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
               items: genres.map(function (name) { return { text: name, kind: "", id: "" } }) })
    return out.filter(function (row) { return row.items.length > 0 })
}
