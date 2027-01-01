.pragma library
.import "dj.js" as Dj
.import "tempo.js" as Tempo

// The command palette's commands, pure so a test can read them. Each runs what a button or
// key of the player does, through the same calls; `run` carries it out by `id`.

var FALLBACK = "search"
// The player's tabs, in the bar's order (PlayerPage.Tab).
var TABS = [
    { name: "now", de: "Jetzt", en: "Now playing", digit: 1 },
    { name: "search", de: "Suchen", en: "Search", digit: 2 },
    { name: "albums", de: "Alben", en: "Albums", digit: 3 },
    { name: "stations", de: "Sender", en: "Stations", digit: 4 },
    { name: "modes", de: "Modi", en: "Modes", digit: 5 }
]

// The window's keys by command id: `en` is what Qt takes and English shows.
var KEYS = {
    toggle: { de: "Leertaste", en: "Space" },
    skip: { de: "Strg+Rechts", en: "Ctrl+Right" },
    back: { de: "Strg+Links", en: "Ctrl+Left" },
    louder: { de: "Strg+Hoch", en: "Ctrl+Up" },
    quieter: { de: "Strg+Runter", en: "Ctrl+Down" },
    faster: { de: "Strg+Plus", en: "Ctrl++" },
    slower: { de: "Strg+Minus", en: "Ctrl+-" },
    normalTempo: { de: "Strg+0", en: "Ctrl+0" },
    settings: { de: "Strg+,", en: "Ctrl+," },
    quit: { de: "Strg+Q", en: "Ctrl+Q" }
}
TABS.forEach(function (tab) {
    KEYS["tab:" + tab.name] = { de: "Strg+" + tab.digit, en: "Ctrl+" + tab.digit }
})

// The sleep timer's choices: `de`, `en` in its menu, `longDe`, `longEn` in the palette.
var SLEEPS = [{ kind: "off", minutes: 0, de: "Aus", en: "Off", longDe: "Schlafzeit aus", longEn: "Sleep timer off" }]
    .concat([15, 30, 45, 60, 90].map(function (m) {
        return { kind: "after", minutes: m, de: m + " Minuten", en: m + " minutes",
                 longDe: "Schlafzeit: " + m + " Minuten", longEn: "Sleep timer: " + m + " minutes" }
    }), [{ kind: "song", minutes: 0, de: "Bis Songende", en: "Until the song ends",
           longDe: "Schlafzeit: bis Songende", longEn: "Sleep timer: until the song ends" }])

/** The sleep timer's choices; an internet radio has no song to end at. */
function sleeps(live) {
    return SLEEPS.filter(function (s) { return !live || s.kind !== "song" })
}

/** What the play button does. */
function playPause(app, running) {
    if (running) {
        app.pause()
        return
    }
    app.resume()
}

/** The shortcut of the command `id` as shown in `lang`; "" for none. */
function keys(id, lang) {
    return KEYS[id] ? KEYS[id][lang] : ""
}

/** The position of the tab `name` in the bar; -1 for none. */
function tabIndex(name) {
    return TABS.map(function (tab) { return tab.name }).indexOf(name)
}

var REPEATS = [
    { id: "off", de: "Nicht wiederholen", en: "Repeat off" },
    { id: "all", de: "Alles wiederholen", en: "Repeat all" },
    { id: "one", de: "Song wiederholen", en: "Repeat song" }
]

// "DJ: often": one command per level of the DJ.
function djEntries() {
    return Dj.LEVELS.map(function (level) {
        return entry("dj:" + level.id, "DJ: " + level.de.toLowerCase(), "DJ: " + level.en.toLowerCase())
    })
}

// "DJ mode: bridge": one command per mode that works.
function djModeEntries(muse) {
    var working = Dj.MODES.filter(function (mode) { return !Dj.locked(mode, muse) })
    return working.map(function (mode) {
        return entry("djmode:" + mode.id, "DJ-Modus: " + mode.de, "DJ mode: " + mode.en.toLowerCase())
    })
}

// The tempo's commands; `key` names the shortcut in KEYS.
var TEMPOS = [
    { id: "faster", key: "faster", de: "Schneller", en: "Faster" },
    { id: "slower", key: "slower", de: "Langsamer", en: "Slower" },
    { id: "normal", key: "normalTempo", de: "Normales Tempo", en: "Normal tempo" }
]

function tempoEntries() {
    return TEMPOS.map(function (t) {
        return { id: "tempo:" + t.id, de: t.de, en: t.en, keysDe: keys(t.key, "de"), keysEn: keys(t.key, "en") }
    })
}

// `keysDe`, `keysEn`: the shortcut as shown in each language, "" for none.
function entry(id, de, en) {
    return { id: id, de: de, en: en, keysDe: keys(id, "de"), keysEn: keys(id, "en") }
}

function sleepEntries(live) {
    return sleeps(live).map(function (s) {
        return entry("sleep:" + s.kind + ":" + s.minutes, s.longDe, s.longEn)
    })
}

function headEntries(context) {
    var list = [entry("headphones", "Kopfhörer einstellen", "Set up headphones")]
    if (context && context.follow !== undefined) {
        list.push(entry("headFollow:" + !context.follow, "Headtracking " + (context.follow ? "aus" : "an"),
                        "Headtracking " + (context.follow ? "off" : "on")))
    }
    if (context && context.head) {
        list.push(entry("centreHead", "Kopf: Vorn ist hier", "Head: front is here"))
    }
    return list
}

function tabEntries() {
    return TABS.map(function (tab) {
        return entry("tab:" + tab.name, "Gehe zu: " + tab.de, "Go to: " + tab.en)
    })
}

function findsWays(context) {
    return !!context && !!(context.muse || context.serverWays)
}

/**
 * All commands. `context.modes`: [{id, de, en}], the modes the page can open;
 * `context.stations`: the same of the stations there are;
 * `context.radios`: [{id, name}], the internet radios; `context.live`: one is on;
 * `context.muse`: AudioMuse-AI is set up; `context.serverWays`: the server finds ways itself;
 * `context.tempo`: the tempo can be changed; `context.head`: the head is followed.
 */
function entries(context) {
    var live = !!(context && context.live)
    var list = [entry("toggle", "Abspielen / Pause", "Play / pause")]
    // A station has no place in a queue to skip through.
    if (!live) {
        list.push(entry("skip", "Nächster Song", "Next song"), entry("back", "Vorheriger Song", "Previous song"))
    }
    list.push(entry("louder", "Lauter", "Louder"), entry("quieter", "Leiser", "Quieter"))
    if (!live) {
        list.push(entry("shuffle", "Warteschlange mischen", "Shuffle the queue"))
        REPEATS.forEach(function (r) {
            list.push(entry("repeat:" + r.id, r.de, r.en))
        })
        list = list.concat(djEntries(), djModeEntries(!!(context && context.muse)))
    }
    if (context && context.tempo) {
        list = list.concat(tempoEntries())
    }
    list = list.concat(headEntries(context), sleepEntries(live), tabEntries())
    list.push(entry("lookback", "Rückblick", "Looking back"))
    if (findsWays(context)) {
        list.push(entry("mix", "Mischung", "Mix"))
    }
    list.push(entry("magic", "Klangzauber", "Sound magic"))
    list.push(entry("settings", "Einstellungen öffnen", "Open settings"))
    ;((context && context.stations) || []).forEach(function (station) {
        list.push(entry("station:" + station.id, "Sender: " + station.de, "Station: " + station.en))
    })
    ;((context && context.radios) || []).forEach(function (radio) {
        list.push(entry("live:" + radio.id, "Internetradio: " + radio.name, "Internet radio: " + radio.name))
    })
    ;((context && context.modes) || []).forEach(function (mode) {
        list.push(entry("mode:" + mode.id, "Modus: " + mode.de, "Mode: " + mode.en))
    })
    list.push(entry("quit", "Beenden", "Quit"))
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
    dj: function (page, parts) { Dj.set(page.app, parts[1]) },
    djmode: function (page, parts) { Dj.setMode(page.app, parts[1]) },
    tempo: function (page, parts) {
        if (parts[1] === "normal") {
            Tempo.reset(page.app)
            return
        }
        Tempo.nudge(page.app, parts[1] === "faster" ? Tempo.STEP : -Tempo.STEP)
    },
    centreHead: function (page) { page.app.headWish("front") },
    headFollow: function (page, parts) { page.app.setSetting("head.follow", parts[1]) },
    headphones: function (page) { Qt.callLater(page.window.openSettings, "headphones") },
    sleep: function (page, parts) { page.app.sleep(parts[1], parseInt(parts[2])) },
    tab: function (page, parts) { page.goTo(parts[1]) },
    // Opening a mode or the settings removes the page: later, as `leaveFor` does.
    settings: function (page) { Qt.callLater(page.window.openSettings) },
    // Later: the palette hands the keys back first.
    magic: function (page) { Qt.callLater(page.openMagic) },
    quit: function (page) { page.window.quit() },
    mode: function (page, parts) { page.leaveFor(parts[1]) },
    lookback: function (page) { page.openLookBack() },
    mix: function (page) { page.openMix() },
    // A station's id has a colon of its own.
    station: function (page, parts) { page.tuneTo(parts.slice(1).join(":")) },
    live: function (page, parts) { page.tuneLiveTo(parts.slice(1).join(":")) }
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
