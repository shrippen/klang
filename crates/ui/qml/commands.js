.pragma library

// The command palette's commands, pure so a test can read them. Each runs what a button or
// key of the player does; CommandPalette.qml carries it out by `id`.

var SEARCH = "search:"
var SLEEP_MINUTES = [15, 30, 45, 60, 90]
var TABS = [
    { de: "Jetzt", en: "Now playing", icon: "media-playback-start", keys: "Ctrl+1" },
    { de: "Suchen", en: "Search", icon: "search", keys: "Ctrl+2" },
    { de: "Alben", en: "Albums", icon: "view-media-album-cover", keys: "Ctrl+3" },
    { de: "Modi", en: "Modes", icon: "view-grid", keys: "Ctrl+4" }
]
var REPEATS = [
    { id: "off", de: "Nicht wiederholen", en: "Repeat off", icon: "media-playlist-repeat" },
    { id: "all", de: "Alles wiederholen", en: "Repeat all", icon: "media-playlist-repeat" },
    { id: "one", de: "Song wiederholen", en: "Repeat song", icon: "media-repeat-single" }
]

function entry(id, de, en, icon, keys) {
    return { id: id, de: de, en: en, icon: icon || "", keys: keys || "" }
}

function sleepEntries() {
    var list = [entry("sleep:off:0", "Schlafzeit aus", "Sleep timer off", "chronometer")]
    SLEEP_MINUTES.forEach(function (m) {
        list.push(entry("sleep:after:" + m, "Schlafzeit: " + m + " Minuten", "Sleep timer: " + m + " minutes", "chronometer"))
    })
    list.push(entry("sleep:song:0", "Schlafzeit: bis Songende", "Sleep timer: until the song ends", "chronometer"))
    return list
}

function tabEntries() {
    return TABS.map(function (tab, index) {
        return entry("tab:" + index, "Gehe zu: " + tab.de, "Go to: " + tab.en, tab.icon, tab.keys)
    })
}

/** All commands. `context.modes`: [{id, de, en}], the modes the page can open. */
function commands(context) {
    var list = [
        entry("toggle", "Abspielen / Pause", "Play / pause", "media-playback-start", "Space"),
        entry("skip", "Nächster Song", "Next song", "media-skip-forward", "Ctrl+Right"),
        entry("back", "Vorheriger Song", "Previous song", "media-skip-backward", "Ctrl+Left"),
        entry("louder", "Lauter", "Louder", "audio-volume-high", "Ctrl+Up"),
        entry("quieter", "Leiser", "Quieter", "audio-volume-low", "Ctrl+Down"),
        entry("shuffle", "Warteschlange mischen", "Shuffle the queue", "media-playlist-shuffle")
    ]
    REPEATS.forEach(function (r) {
        list.push(entry("repeat:" + r.id, r.de, r.en, r.icon))
    })
    list = list.concat(sleepEntries(), tabEntries())
    list.push(entry("settings", "Einstellungen öffnen", "Open settings", "settings-configure"))
    ;((context && context.modes) || []).forEach(function (mode) {
        list.push(entry("mode:" + mode.id, "Modus: " + mode.de, "Mode: " + mode.en, "view-grid"))
    })
    return list
}

/** The name in one language ("de" or "en"). */
function nameOf(item, lang) {
    return lang === "de" ? item.de : item.en
}

/** The entry that searches for what was typed; `de` and `en` hold the quoted text. */
function searchEntry(text) {
    return entry(SEARCH + text, "Suchen nach „" + text + "“", "Search for “" + text + "”", "search")
}

/**
 * Entries whose German or English name has every word of `text` (any case); those matching in
 * `lang` first. No match for non-empty text: the one entry that searches for it.
 */
function matches(entries, text, lang) {
    var words = text.toLowerCase().split(/\s+/).filter(function (w) { return w !== "" })
    function has(item, key) {
        var name = item[key].toLowerCase()
        return words.every(function (w) { return name.indexOf(w) >= 0 })
    }
    var own = lang === "de" ? "de" : "en"
    var other = own === "de" ? "en" : "de"
    var first = entries.filter(function (e) { return has(e, own) })
    var rest = entries.filter(function (e) { return !has(e, own) && has(e, other) })
    var hits = first.concat(rest)
    if (hits.length === 0 && words.length > 0) {
        return [searchEntry(text.trim())]
    }
    return hits
}

/** The text a search entry looks for, else null. */
function searchText(id) {
    return id.indexOf(SEARCH) === 0 ? id.substring(SEARCH.length) : null
}
