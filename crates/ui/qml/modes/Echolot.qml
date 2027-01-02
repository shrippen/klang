import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."
import "../range.js" as Range
import "../colors.js" as Colors
import "../songs.js" as Songs
import "../lang.js" as Lang
import "../lookback.js" as Back

// Echolot: sonar in four dimensions. Songs hang in the dark around the listener (three
// dimensions of space) and in a year (the fourth). A ping is a ring that grows through space
// *and* time; each song it reaches answers once from its place, then shows itself for a
// while. A seen song can be held.
//
//   top view (y ahead, x right)          time axis
//        ·  ← stem = height               2008 ─┬──┬──●──┬── 2020
//     ◯ ring                                    └─ ping reach ─┘   ▲ the year you listen in
//        ▲ you
//
// Space: valence turns the song round the listener (0.5 straight ahead), energy lifts it
// (calm below, loud above), its distance (3 to 15 m) comes from its id. Time: the year the
// song's album was heard most (listening history), else the song's own year.
// 4D distance:  d4 = sqrt(d3^2 + (yearM * years apart)^2); the ring reaches a song when its
// radius equals d4, so a song of another year answers later, and sounds duller (low-pass by
// years) and a little quieter. The ping is the mode raising each part's gain at that moment.
//
// Loads run one after the other: history (with its albums and songs), the songs' sounds; or,
// without a history, the catalog.
//
// Screenshot switch (demo build only): --act ping  pings and lets it travel;
// --act past  does so from the oldest year.
ModePage {
    id: page

    title: t("Echolot", "Sonar")
    thought: t(
        "Du sitzt im Dunkeln und pingst. Die Lieder antworten aus ihrer Richtung, über dir, unter dir, hinter dir, und aus ihrem Jahr: je weiter ein Jahr entfernt ist, desto später und dumpfer kommt das Echo. Was antwortet, wird sichtbar; halte es fest, und es klingt weiter.",
        "You sit in the dark and ping. Songs answer from their direction, above you, below you, behind you, and from their year: the further a year is, the later and duller the echo. What answers becomes visible; hold it and it keeps sounding.")
    needs: t(
        "Stimmung und Energie je Lied aus AudioMuse-AI (Richtung und Höhe), dein Hörverlauf (Jahr), Alben aus Navidrome. Quellen mit Ort, oben und hinten nur über Kopfhörer.",
        "Mood and energy per song from AudioMuse-AI (direction and height), your listening history (year), albums from Navidrome. Sources with a place; above and behind only on headphones.")

    // Songs: this many albums from the log, this many songs of each; or this many of the catalog.
    readonly property int albumCount: 6
    readonly property int perAlbum: 2
    readonly property int catalogCount: 14
    // Space: distance range, a turn of the whole circle for valence (not quite, so the seam
    // stays behind), the highest elevation (degrees) at energy 1.
    readonly property real nearM: 3
    readonly property real farM: 15
    readonly property real turnShare: 0.9
    readonly property real maxElevDeg: 40
    // Time: the whole span of years counts this many metres of distance.
    readonly property real timeSpanM: 12
    readonly property real pingMps: 9
    readonly property real rangeM: 22
    // A year apart dulls: lowpass = clearHz / (1 + years^2 * dullness), never below floorHz;
    // the whole span takes this share off the level.
    readonly property real clearHz: 16000
    readonly property real dullness: 0.15
    readonly property real floorHz: 300
    readonly property real farDim: 0.5
    // The answer: full for holdS, then fading out over fadeS. A held song sounds at heldGain.
    readonly property real echoGain: 0.9
    readonly property real heldGain: 0.8
    readonly property real holdS: 0.35
    readonly property real fadeS: 1.2
    // A song stays visible this long after its answer, fading over seeFadeS.
    readonly property real seeS: 5
    readonly property real seeFadeS: 4
    // The scene goes out this often; the engine glides over `glideS`.
    readonly property int sendMs: 100
    readonly property real glideS: 0.12
    readonly property real stepYears: 1
    // Wheel units of one notch, and what is left of the last events.
    readonly property real wheelNotch: 120
    property real wheelRest: 0
    readonly property real bigStepYears: 5
    readonly property int hitPx: KanteStyle.unit(22)
    // The view: ring spacing, the stem scale (a metre of height in metres of plan).
    readonly property real gridM: 5
    readonly property real stemScale: 0.3
    readonly property int dotPx: KanteStyle.unit(12)
    readonly property int axisH: KanteStyle.unit(54)
    readonly property int axisPad: KanteStyle.unit(28)
    readonly property int tickGapPx: KanteStyle.unit(56)
    readonly property int legendAt: KanteStyle.unit(900)
    readonly property real actSeconds: 2.4
    readonly property real actStep: 0.05

    readonly property string act: window ? window.arg("--act", "") : ""

    // The songs: {id, title, artist, album, year, dated, known, x, y, z}. `known`: its sound
    // (valence, energy) is known; else it stands on the circle at height 0.
    property var songs: []
    // id -> {at: clock of its last answer, held}
    property var echoes: ({})
    // [{t0, year}]
    property var pings: []
    property real clock: 0
    property real at: 0
    property string pickId: ""
    // What went differently, in words: shown under the view.
    property var notes: []
    /** The last `history`, for what it lacks ({by, unread}). */
    property var told: ({})
    /** `notes` say what the history lacks: no song came from it. */
    property bool saidInNotes: false
    property bool built: false
    /** What the keys play. */
    readonly property Item stage: sonar
    /** A window too low for the sonar beside all the words: hints go into a tip. */
    readonly property bool low: height < KanteStyle.unit(520)
    readonly property string howTo: t(answered + " von " + Lang.count(songs.length, "Lied", "Liedern") + " sichtbar. Antwort antippen oder H: festhalten. Zeit: Achse, Mausrad, Pfeiltasten (Bild auf/ab: 5 Jahre).",
                                      answered + " of " + Lang.count(songs.length, "song", "songs") + " visible. Tap an answer or H: hold it. Time: axis, mouse wheel, arrow keys (page up/down: 5 years).")

    // Loading, one after the other: phase history, sounds or catalog.
    property string phase: "history"
    // The load of the chain's step now; EcholotEmpty shows it.
    property alias loadState: load
    property var pool: []
    property bool historyFailed: false

    readonly property int oldest: songs.length > 0 ? Math.min.apply(null, songs.map(function (s) { return s.year })) : 0
    readonly property int newest: songs.length > 0 ? Math.max.apply(null, songs.map(function (s) { return s.year })) : 0
    readonly property int span: newest - oldest
    readonly property real yearM: timeSpanM / Math.max(1, span)
    readonly property int answered: songs.filter(function (s) { return shownOf(s) > 0 }).length
    readonly property var picked: Songs.byId(songs, pickId)
    withoutPhones: t("Mit Kopfhörern hörst du auch oben, unten und hinten: Einstellungen, „Hören über“.",
        "With headphones you also hear above, below and behind: settings, “Listen on”.")
    readonly property var heard: loudBySong()

    readonly property var legendModel: [
        { color: KanteStyle.focusColor, text: page.t("Lied; blasser = anderes Jahr", "Song; paler = another year") },
        { color: KanteStyle.mutedTextColor, marker: "line", text: page.t("Strich: Höhe (hoch = über dir, runter = unter dir)", "Stem: height (up = above you, down = below you)") },
        { color: KanteStyle.focusColor, marker: "ring", text: page.t("Ping: Ring durch Raum und Zeit", "Ping: ring through space and time") },
        { color: KanteStyle.strongTextColor, marker: "ring", text: page.t("Gehalten", "Held") }
    ]
    // The same keys in one line; what they mean in full is in the tip.
    readonly property var shortLegend: legendModel.map(function (key, i) {
        return { color: key.color, marker: key.marker, text: shortKeys[i] }
    })
    readonly property var shortKeys: [t("Lied", "Song"), t("Höhe", "Height"), "Ping", t("Gehalten", "Held")]


    // The wheel moves one step per notch; the small deltas of a touchpad add up to one.
    // Sideways and zero deltas move nothing.
    function wheel(delta) {
        wheelRest += delta
        var notches = Math.trunc(wheelRest / wheelNotch)
        wheelRest -= notches * wheelNotch
        if (notches !== 0) {
            go(at - notches * stepYears)
        }
    }

    function go(year) { at = Range.clamp(Math.round(year), oldest, newest) }

    // A stable 0..1 from an id: the same song always stands at the same distance.
    function unit(id) {
        var h = 7
        for (var i = 0; i < id.length; i++) {
            h = (h * 31 + id.charCodeAt(i)) % 100003
        }
        return h / 100003
    }

    // The place of a song: valence turns it, energy lifts it, its id sets the distance.
    function place(s, index, count) {
        var d = nearM + unit(s.id) * (farM - nearM)
        var turn = s.known ? (s.valence - 0.5) * 2 * Math.PI * turnShare : index / count * 2 * Math.PI
        var lift = s.known ? (s.energy - 0.5) * 2 * maxElevDeg * Math.PI / 180 : 0
        return {
            x: d * Math.cos(lift) * Math.sin(turn),
            y: d * Math.cos(lift) * Math.cos(turn),
            z: d * Math.sin(lift)
        }
    }

    function lowpass(years) {
        return Math.max(floorHz, clearHz / (1 + years * years * dullness))
    }

    function dist4(s, year) {
        var dy = (s.year - year) * yearM
        return Math.sqrt(s.x * s.x + s.y * s.y + s.z * s.z + dy * dy)
    }

    // ---- loading -------------------------------------------------------------------

    function begin() {
        phase = "history"
        notes = []
        told = {}
        saidInNotes = false
        load.request = app.loadHistory(JSON.stringify(Back.years(new Date())))
    }

    function viaCatalog(why) {
        if (why !== "") {
            notes = notes.concat([why])
        }
        phase = "catalog"
        load.request = app.loadCatalog(catalogCount)
    }

    // One row per album: the year it was heard most, the hours in all; the top ones.
    function topAlbums(rows) {
        var byId = {}
        rows.forEach(function (row) {
            if (row.albumId === "") {
                return
            }
            var a = byId[row.albumId] || { albumId: row.albumId, hours: 0, bestHours: -1, year: row.year, state: row.state, songs: row.songs }
            a.hours += row.hours
            if (row.hours > a.bestHours) {
                a.bestHours = row.hours
                a.year = row.year
            }
            byId[row.albumId] = a
        })
        return Object.keys(byId).map(function (k) { return byId[k] })
            .sort(function (a, b) { return b.hours - a.hours }).slice(0, albumCount)
    }

    // The songs of the top albums of the log, `perAlbum` of each, dated by the year the album
    // was heard most; then their sounds.
    function onHistory(failed) {
        told = failed || !app.history ? {} : JSON.parse(app.history)
        var queue = topAlbums(told.rows || [])
        // With songs from the log, the line under the notes says it.
        var missing = Back.missing(told, app.connection, Lang.de)
        historyFailed = failed
        var failedAlbums = queue.filter(function (a) { return a.state === "failed" }).length
        var goneAlbums = queue.filter(function (a) { return a.state === "gone" }).length
        pool = []
        queue.forEach(function (a) {
            a.songs.slice(0, perAlbum).forEach(function (s) { pool.push({ song: s, year: a.year, dated: true }) })
        })
        if (queue.length === 0 && missing !== "") {
            saidInNotes = true
            viaCatalog(missing + " " + t("Das Jahr ist das des Liedes.", "A song's year is its own."))
            return
        }
        if (queue.length === 0) {
            viaCatalog(failed
                ? t("Der Hörverlauf ließ sich nicht laden: das Jahr ist das des Liedes.", "The listening history could not be loaded: a song's year is its own.")
                : t("Noch kein Hörverlauf: das Jahr ist das des Liedes.", "No listening history yet: a song's year is its own."))
            return
        }
        if (pool.length === 0) {
            viaCatalog(failedAlbums > 0
                ? t("Die Alben des Hörverlaufs ließen sich nicht laden (Server nicht erreichbar?): das Jahr ist das des Liedes.",
                    "The albums of the listening history could not be loaded (server away?): a song's year is its own.")
                : t("Die Alben des Hörverlaufs liegen nicht in der Bibliothek: das Jahr ist das des Liedes.",
                    "The albums of the listening history are not in the library: a song's year is its own."))
            return
        }
        if (failedAlbums > 0) {
            notes = notes.concat([t(Lang.count(failedAlbums, "Album des Hörverlaufs ließ", "Alben des Hörverlaufs ließen") + " sich nicht laden.",
                                    Lang.count(failedAlbums, "album", "albums") + " of the listening history could not be loaded.")])
        }
        if (goneAlbums > 0) {
            notes = notes.concat([t(Lang.count(goneAlbums, "Album des Hörverlaufs liegt", "Alben des Hörverlaufs liegen") + " nicht mehr in der Bibliothek.",
                                    Lang.count(goneAlbums, "album of the listening history is", "albums of the listening history are") + " no longer in the library.")])
        }
        phase = "sounds"
        load.request = app.loadSounds(JSON.stringify(pool.map(function (p) { return p.song.id })))
    }

    function onSounds(failed) {
        var sounds = {}
        if (!failed && app.catalog) {
            JSON.parse(app.catalog).forEach(function (s) { sounds[s.id] = s })
        }
        var entries = phase === "sounds" ? pool : (failed || !app.catalog ? [] : JSON.parse(app.catalog)).map(function (s) {
            return { song: s, year: s.year || 0, dated: !!s.year }
        })
        finish(entries, sounds)
    }

    function finish(entries, sounds) {
        var list = entries.map(function (e) {
            var sound = sounds[e.song.id] || e.song
            var known = sound.energy !== undefined && sound.energy !== null && sound.valence !== undefined && sound.valence !== null
            return {
                id: e.song.id, title: e.song.title, artist: e.song.artist, album: e.song.album || "",
                year: e.year, dated: e.dated, known: known, energy: known ? sound.energy : 0, valence: known ? sound.valence : 0.5,
                x: 0, y: 0, z: 0
            }
        })
        var extra = []
        if (list.some(function (s) { return !s.dated })) {
            var fallback = Math.max.apply(null, list.filter(function (s) { return s.dated }).map(function (s) { return s.year }).concat([new Date().getFullYear()]))
            list.forEach(function (s) { s.year = s.dated ? s.year : fallback })
            extra.push(t("Lieder ohne Jahr zählen als heute.", "Songs without a year count as today."))
        }
        if (list.length > 0 && list.some(function (s) { return !s.known })) {
            extra.push(t("Ohne Analyse von AudioMuse-AI stehen manche Lieder im Kreis, auf Ohrhöhe.",
                         "Without AudioMuse-AI's analysis some songs stand in a circle, at ear height."))
        }
        list.forEach(function (s, i) { Object.assign(s, place(s, i, list.length)) })
        notes = notes.concat(extra)
        songs = list
        at = newest
        built = true
        if (act === "ping" || act === "past") {
            actPing()
        }
    }

    function loaded(what, failed) {
        if (what === "history") {
            onHistory(failed)
        } else {
            onSounds(failed)
        }
    }

    // ---- ping, answers, holding ----------------------------------------------------

    function ping() {
        pings = pings.concat([{ t0: clock, year: at }])
    }

    function answer(s) {
        var next = Object.assign({}, echoes)
        next[s.id] = { at: clock, held: echoes[s.id] ? echoes[s.id].held : false }
        echoes = next
        pickId = s.id
    }

    function hold(s) {
        var next = Object.assign({}, echoes)
        var old = echoes[s.id] || { at: clock }
        next[s.id] = { at: old.at, held: !old.held }
        echoes = next
        pickId = s.id
    }

    // How far a ping has come, and which songs it reaches in this step.
    function advance(dt) {
        var before = clock
        clock += dt
        var alive = []
        pings.forEach(function (p) {
            songs.forEach(function (s) {
                var reach = p.t0 + dist4(s, p.year) / pingMps
                if (reach > before && reach <= clock) {
                    answer(s)
                }
            })
            if ((clock - p.t0) * pingMps < rangeM) {
                alive.push(p)
            }
        })
        if (alive.length !== pings.length) {
            pings = alive
        }
    }

    function actPing() {
        if (act === "past") {
            at = oldest
        }
        ping()
        for (var t = 0; t < actSeconds; t += actStep) {
            advance(actStep)
        }
    }

    // How strongly a song shows: 1 held or just answered, then fading out; 0 unheard.
    function shownOf(s) {
        var e = echoes[s.id]
        if (!e) {
            return 0
        }
        if (e.held) {
            return 1
        }
        return Range.clamp(1 - (clock - e.at - seeS) / seeFadeS, 0, 1)
    }

    // The song's level now: its answer's envelope, or held; for the year it is heard from.
    function gainOf(s) {
        var e = echoes[s.id]
        if (!e) {
            return 0
        }
        var age = clock - e.at
        var env = age < holdS ? 1 : Range.clamp(1 - (age - holdS) / fadeS, 0, 1)
        var level = Math.max(env * echoGain, e.held ? heldGain : 0)
        var far = Math.abs(s.year - at) / Math.max(1, span)
        return level * (1 - farDim * far)
    }

    function send() {
        var parts = songs.map(function (s) {
            return {
                id: s.id,
                gain: gainOf(s),
                place: { x: s.x, y: s.y, z: s.z },
                strip: { lowpass: lowpass(Math.abs(s.year - at)) }
            }
        })
        if (parts.length > 0) {
            app.scene(JSON.stringify(parts), glideS)
        }
    }

    // What became of the listening log, in a clause for the empty state.
    function logWords(german) {
        if (historyFailed) {
            return german ? "der Hörverlauf ließ sich nicht laden" : "the listening history could not be loaded"
        }
        return german ? "der Hörverlauf nennt keine Lieder" : "the listening history names no songs"
    }

    function heightWords(z) {
        var m = Math.abs(Math.round(z))
        return m === 0 ? t("auf Ohrhöhe", "at ear height")
            : z > 0 ? t(m + " m über dir", m + " m above you") : t(m + " m unter dir", m + " m below you")
    }

    function describeSong(s) {
        return s.title + " · " + s.artist + (s.album !== "" ? " (" + s.album + ")" : "") + ", " + s.year
            + (s.dated ? "" : t(" (ohne Jahr)", " (no year)")) + ", " + Math.round(Math.hypot(s.x, s.y)) + " m, " + heightWords(s.z)
    }

    // A key does its thing; false when it is none of ours.
    function press(key) {
        if (key === Qt.Key_Space || key === Qt.Key_Return) {
            ping()
            return true
        }
        if (key === Qt.Key_H && picked) {
            hold(picked)
            return true
        }
        var moves = {}
        moves[Qt.Key_Left] = moves[Qt.Key_Down] = at - stepYears
        moves[Qt.Key_Right] = moves[Qt.Key_Up] = at + stepYears
        moves[Qt.Key_PageDown] = at - bigStepYears
        moves[Qt.Key_PageUp] = at + bigStepYears
        moves[Qt.Key_Home] = oldest
        moves[Qt.Key_End] = newest
        if (moves[key] === undefined) {
            return false
        }
        go(moves[key])
        return true
    }

    Component.onCompleted: begin()

    // The chain's loads, one after the other: each step asks the next from `loaded`. A failed
    // load leaves its property as an earlier load left it: `loaded` does not read it.
    LoadState {
        id: load
        app: page.app
        history: page.phase === "history"
        display: false
        onFinished: function (kind, outcome) { page.loaded(kind, outcome === "failed") }
    }

    FrameAnimation {
        running: page.built && page.songs.length > 0 && !page.paused
        onTriggered: page.advance(frameTime)
    }

    Timer {
        interval: page.sendMs
        running: page.built && page.songs.length > 0 && !page.paused
        repeat: true
        triggeredOnStart: true
        onTriggered: page.send()
    }

    // ---- the sonar view ------------------------------------------------------------

    Item {
        id: sonar
        objectName: "stage"
        anchors { fill: parent; bottomMargin: bar.height + page.margin + KanteStyle.unit(8) }
        visible: page.songs.length > 0
        clip: true
        focus: true
        activeFocusOnTab: true
        Accessible.role: Accessible.Pane
        Accessible.name: page.t("Sonar von oben: du in der Mitte, vorn oben. Leertaste pingt, H hält das letzte Lied, Pfeiltasten links und rechts wechseln das Jahr.",
                                "Sonar from above: you in the middle, ahead is up. Space pings, H holds the last song, arrow keys left and right change the year.")

        readonly property real cx: width / 2
        readonly property real cy: height / 2
        // Round the outer ring there is room for "ahead" above it.
        readonly property real k: Math.max(1, (Math.min(width, height) / 2 - ahead.y - ahead.height - KanteStyle.unit(4)) / page.farM)

        function dotAt(s) {
            return Qt.point(cx + s.x * k, cy - s.y * k - s.z * k * page.stemScale)
        }

        function press(px, py) {
            forceActiveFocus()
            for (var i = 0; i < page.songs.length; i++) {
                var s = page.songs[i]
                var p = dotAt(s)
                if (page.shownOf(s) > 0.2 && Math.hypot(p.x - px, p.y - py) < page.hitPx) {
                    page.hold(s)
                    return
                }
            }
            page.ping()
        }

        Keys.onPressed: function (e) { e.accepted = page.press(e.key) }

        Rectangle { anchors.fill: parent; color: KanteStyle.sunkenColor }

        // Distance rings with their metres.
        Repeater {
            model: Math.floor(page.farM / page.gridM)
            delegate: Item {
                required property int index
                readonly property real r: (index + 1) * page.gridM * sonar.k
                Rectangle {
                    x: sonar.cx - parent.r
                    y: sonar.cy - parent.r
                    width: parent.r * 2
                    height: width
                    radius: width / 2
                    color: "transparent"
                    border.width: KanteStyle.lineWidth
                    border.color: KanteStyle.mutedTextColor
                    opacity: 0.35
                }
                QQC2.Label {
                    objectName: "ring " + index
                    // Rings closer than a number is wide: only the outer one says its distance.
                    visible: page.gridM * sonar.k >= width + KanteStyle.unit(4) || index + 1 === Math.floor(page.farM / page.gridM)
                    textFormat: Text.PlainText
                    x: Math.min(sonar.cx + parent.r + KanteStyle.unit(4), sonar.width - width)
                    y: sonar.cy - height
                    text: (index + 1) * page.gridM + " m"
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.smallFont
                }
            }
        }

        // The pings: rings growing; a ring is the reach in space at the year it was sent from.
        Repeater {
            model: page.pings
            delegate: Rectangle {
                required property var modelData
                readonly property real r: Math.max(0, (page.clock - modelData.t0) * page.pingMps)
                x: sonar.cx - r * sonar.k
                y: sonar.cy - r * sonar.k
                width: r * 2 * sonar.k
                height: width
                radius: width / 2
                color: "transparent"
                border.width: KanteStyle.unit(2)
                border.color: KanteStyle.focusColor
                opacity: Math.max(0, 1 - r / page.rangeM)
            }
        }

        MouseArea {
            anchors.fill: parent
            onPressed: function (m) { sonar.press(m.x, m.y) }
            onWheel: function (w) { page.wheel(w.angleDelta.y) }
        }

        // Below the songs: Plasma's Label would take the pointer from a dot under it.
        KanteSectionLabel {
            id: ahead
            anchors { top: parent.top; horizontalCenter: parent.horizontalCenter; topMargin: page.headRoom }
            text: page.t("Vorn", "Ahead")
        }

        Repeater {
            model: page.songs
            delegate: Item {
                id: mark
                required property var modelData
                readonly property real shown: { page.clock; return page.shownOf(modelData) }
                readonly property bool held: page.echoes[modelData.id] ? page.echoes[modelData.id].held : false
                readonly property real sounding: Math.min(1, (page.heard[modelData.id] || 0) * 4)
                readonly property real away: page.span > 0 ? Math.abs(modelData.year - page.at) / page.span : 0
                readonly property point dot: sonar.dotAt(modelData)
                readonly property real stem: modelData.z * sonar.k * page.stemScale
                visible: shown > 0.01
                opacity: shown

                // Where it stands on the floor, and the stem up (above) or down (below) to it.
                Rectangle {
                    x: sonar.cx + modelData.x * sonar.k - width / 2
                    y: sonar.cy - modelData.y * sonar.k - height / 2
                    width: KanteStyle.unit(6)
                    height: width
                    radius: width / 2
                    color: "transparent"
                    border.width: KanteStyle.lineWidth
                    border.color: KanteStyle.mutedTextColor
                }
                Rectangle {
                    x: mark.dot.x - width / 2
                    y: Math.min(mark.dot.y, mark.dot.y + mark.stem)
                    width: KanteStyle.lineWidth
                    height: Math.abs(mark.stem)
                    color: KanteStyle.mutedTextColor
                }
                Rectangle {
                    x: mark.dot.x - width / 2
                    y: mark.dot.y - height / 2
                    width: page.dotPx + (mark.held ? KanteStyle.unit(6) : 0) + mark.sounding * KanteStyle.unit(8)
                    height: width
                    radius: width / 2
                    color: Colors.mix(KanteStyle.focusColor, KanteStyle.mutedTextColor, mark.away)
                    border.width: mark.held ? KanteStyle.unit(2) : 0
                    border.color: KanteStyle.strongTextColor
                }
                // Text, not Label: Plasma's takes the pointer from other songs' dots below.
                Text {
                    textFormat: Text.PlainText
                    x: mark.dot.x - width / 2
                    y: mark.dot.y - page.dotPx - height
                    width: Math.min(implicitWidth, KanteStyle.unit(160))
                    text: modelData.title
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignHCenter
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.smallFont
                }
                // A real area around the dot for the tip (the mark itself has no size).
                Item {
                    x: mark.dot.x - width / 2
                    y: mark.dot.y - height / 2
                    width: page.hitPx
                    height: width
                    KanteHoverTip { text: page.describeSong(modelData) }
                }
            }
        }

        // The listener, facing up.
        Rectangle {
            x: sonar.cx - width / 2
            y: sonar.cy - height / 2
            width: KanteStyle.unit(16)
            height: width
            radius: width / 2
            color: KanteStyle.strongTextColor
        }
        Rectangle {
            x: sonar.cx - width / 2
            y: sonar.cy - KanteStyle.unit(18)
            width: KanteStyle.unit(8)
            height: width
            rotation: 45
            color: KanteStyle.strongTextColor
        }
        Rectangle {
            anchors { right: parent.right; top: parent.top; margins: page.margin; topMargin: page.headRoom }
            width: Math.min(legend.implicitWidth, sonar.width / 3) + KanteStyle.unit(12)
            height: legend.implicitHeight + KanteStyle.unit(12)
            color: KanteStyle.backgroundColor
            visible: sonar.width > page.legendAt

            KanteLegend {
                id: legend
                anchors { fill: parent; margins: KanteStyle.unit(6) }
                model: page.legendModel
            }
        }

        KanteBrackets { anchors.fill: parent; active: sonar.activeFocus }
    }

    // ---- bar: the time axis and words -----------------------------------------------

    ColumnLayout {
        id: bar
        visible: page.songs.length > 0
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: page.margin }
        spacing: KanteStyle.unit(4)

        QQC2.Label {
            id: heading
            textFormat: Text.PlainText
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: page.picked ? page.describeSong(page.picked)
                : page.t("Tippe auf die Fläche oder drücke die Leertaste: Ping.", "Tap the view or press space: ping.")
            color: page.picked ? KanteStyle.strongTextColor : KanteStyle.textColor
            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.2)
            elide: Text.ElideRight

            Accessible.description: tip.text
            KanteHoverTip {
                id: tip
                objectName: "echolotTip"
                text: page.low ? [heading.text, page.howTo, page.earsHint].join(" ").trim() : ""
            }
        }
        QQC2.Label {
            objectName: "echolotHint"
            textFormat: Text.PlainText
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: !page.low
            text: page.howTo
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
            wrapMode: Text.WordWrap
        }

        EcholotTimeline {
            objectName: "timeline"
            host: page
            Layout.fillWidth: true
            Layout.preferredHeight: page.axisH
        }

        KanteLegend {
            objectName: "echolotKey"
            Layout.fillWidth: true
            visible: sonar.width <= page.legendAt
            model: page.low ? page.shortLegend : page.legendModel

            KanteHoverTip {
                text: page.low ? page.legendModel.map(function (key) { return key.text }).join(" · ") : ""
            }
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.span === 0
            text: page.t("Alle Lieder stammen aus demselben Jahr: die Zeitachse hat nichts zu ordnen.",
                         "All songs are from the same year: the time axis has nothing to order.")
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.notes.length > 0
            text: page.notes.join(" ")
            color: KanteStyle.warningColor
            font: KanteStyle.smallFont
            wrapMode: Text.WordWrap
        }
        HistoryNote {
            Layout.fillWidth: true
            app: page.app
            told: page.told
            worded: !page.saidInNotes
            visible: worded ? words !== "" : told.by === "plain"
            stage: sonar
            onAgreed: page.begin()
        }
        EarsHint {
            visible: !page.low && page.earsHint !== ""
            page: page
            Layout.fillWidth: true
        }
    }

    EcholotEmpty { host: page }
}
