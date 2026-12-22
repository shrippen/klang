.pragma library

// The command palette's commands, pure so a test can read them. Each runs what a button or
// key of the player does, through the same calls; `run` carries it out by `id`.

var FALLBACK = "search"
var SLEEP_MINUTES = [15, 30, 45, 60, 90]
var TABS = [
    { de: "Jetzt", en: "Now playing", keys: "1" },
    { de: "Suchen", en: "Search", keys: "2" },
    { de: "Alben", en: "Albums", keys: "3" },
    { de: "Modi", en: "Modes", keys: "4" }
]
var REPEATS = [
    { id: "off", de: "Nicht wiederholen", en: "Repeat off" },
    { id: "all", de: "Alles wiederholen", en: "Repeat all" },
    { id: "one", de: "Song wiederholen", en: "Repeat song" }
]

// `keysDe`, `keysEn`: the shortcut as shown in each language, "" for none.
function entry(id, de, en, keysDe, keysEn) {
    return { id: id, de: de, en: en, keysDe: keysDe || "", keysEn: keysEn || "" }
}

function sleepEntries() {
    var list = [entry("sleep:off:0", "Schlafzeit aus", "Sleep timer off")]
    SLEEP_MINUTES.forEach(function (m) {
        list.push(entry("sleep:after:" + m, "Schlafzeit: " + m + " Minuten", "Sleep timer: " + m + " minutes"))
    })
    list.push(entry("sleep:song:0", "Schlafzeit: bis Songende", "Sleep timer: until the song ends"))
    return list
}

function tabEntries() {
    return TABS.map(function (tab, index) {
        return entry("tab:" + index, "Gehe zu: " + tab.de, "Go to: " + tab.en, "Strg+" + tab.keys, "Ctrl+" + tab.keys)
    })
}

/** All commands. `context.modes`: [{id, de, en}], the modes the page can open. */
function entries(context) {
    var list = [
        entry("toggle", "Abspielen / Pause", "Play / pause", "Leertaste", "Space"),
        entry("skip", "Nächster Song", "Next song", "Strg+Rechts", "Ctrl+Right"),
        entry("back", "Vorheriger Song", "Previous song", "Strg+Links", "Ctrl+Left"),
        entry("louder", "Lauter", "Louder", "Strg+Hoch", "Ctrl+Up"),
        entry("quieter", "Leiser", "Quieter", "Strg+Runter", "Ctrl+Down"),
        entry("shuffle", "Warteschlange mischen", "Shuffle the queue")
    ]
    REPEATS.forEach(function (r) {
        list.push(entry("repeat:" + r.id, r.de, r.en))
    })
    list = list.concat(sleepEntries(), tabEntries())
    list.push(entry("settings", "Einstellungen öffnen", "Open settings"))
    ;((context && context.modes) || []).forEach(function (mode) {
        list.push(entry("mode:" + mode.id, "Modus: " + mode.de, "Mode: " + mode.en))
    })
    return list
}

/**
 * The commands as KanteCommandPalette takes them: the name in `lang` ("de" or "en") shown,
 * the other one in `also` so both find it.
 */
function commands(context, lang) {
    var german = lang === "de"
    return entries(context).map(function (e) {
        return {
            id: e.id,
            text: german ? e.de : e.en,
            also: german ? e.en : e.de,
            keys: german ? e.keysDe : e.keysEn
        }
    })
}

/** The fallback entry: a search for what was typed. */
function fallback(query, lang) {
    var text = query.trim()
    return { id: FALLBACK, text: lang === "de" ? "Suchen nach „" + text + "“" : "Search for “" + text + "”" }
}

// What each kind of id does, by the part before the first colon. `page` is the PlayerPage.
var RUNNERS = {
    toggle: function (page) { page.playPause() },
    skip: function (page) { page.app.skip() },
    back: function (page) { page.app.back() },
    louder: function (page) { page.louder(page.volumeStep) },
    quieter: function (page) { page.louder(-page.volumeStep) },
    shuffle: function (page) { page.app.shuffle() },
    repeat: function (page, parts) { page.app.repeat(parts[1]) },
    sleep: function (page, parts) { page.app.sleep(parts[1], parseInt(parts[2])) },
    tab: function (page, parts) { page.goTo(parseInt(parts[1])) },
    // Opening a mode or the settings removes the page: later, as `leaveFor` does.
    settings: function (page) { Qt.callLater(page.window.openSettings) },
    mode: function (page, parts) { page.leaveFor(parts[1]) }
}

/** Runs the command `id` (the search: for the words in `query`) on the PlayerPage. */
function run(page, id, query) {
    if (id === FALLBACK) {
        page.searchFor(query.trim())
        return
    }
    var parts = id.split(":")
    var runner = RUNNERS[parts[0]]
    if (runner) {
        runner(page, parts)
    }
}
