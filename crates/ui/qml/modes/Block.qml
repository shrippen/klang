import QtQuick
import Kante
import ".."
import "block.js" as Block
import "../tempo.js" as Tempo
import "../lang.js" as Lang
import "../radio.js" as Radio

// Block: the albums live in a house, a floor per decade. A window is lit if it was heard
// lately. A ring plays one album whole, in order, and then there is silence.
//
//   [ sky, roof            ][ bell board ]   BlockHouse, BlockRoof, BlockBoard
//   [ storeys of windows   ][ rung album ]   BlockWindow, BlockFlat
//   [ ground floor, door   ][ its songs  ]   BlockGround
//
// Narrow, the board stands below the house.
//
// Screenshot hooks (demo build only, window.arg): --hour 23  the sky at that hour;
// --act ring  rings a window; --act end  rings it just before its end.
ModePage {
    id: page
    byPointer: true

    title: t("Block", "Tenement")
    thought: t(
        "Ein Album ist ein Zuhause, kein Haufen Lieder. Deine Platten wohnen in diesem Haus, ein Stockwerk je Jahrzehnt; ein Fenster leuchtet, wenn du kürzlich da warst. Einmal klingeln: Das Album läuft bis zu seinem Ende, dann ist das Haus still.",
        "An album is a home, not a pile of songs. Your records live in this house, a floor per decade; a window is lit if you were there lately. Ring once: the album plays to its end, then the house is silent.")
    needs: t(
        "Die Alben aus Navidrome mit Jahr und letztem Hören. Geklingelt ersetzt das Album die Warteschlange; die alte liegt unter „Weiterhören“.",
        "Navidrome's albums with year and last play. A ring puts the album in place of the queue; the old one waits under \"Carry on\".")

    // The most one request brings.
    readonly property int pageSize: 500
    readonly property int narrowBelow: KanteStyle.unit(700)
    readonly property int boardWidth: KanteStyle.unit(320)
    readonly property int boardShut: KanteStyle.unit(112)
    readonly property int boardOpen: KanteStyle.unit(360)
    readonly property real boardShare: 0.45
    readonly property int tickMs: 1000
    readonly property int hourTickMs: 60000
    // The end is heard this long before it, for a picture of the silence.
    readonly property real shownTailS: 2

    readonly property bool narrow: width < narrowBelow
    property var albums: []
    property int offset: 0

    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    readonly property var entries: queue.entries || []
    readonly property bool sounding: song !== null && !paused
    readonly property string playing: song ? song.albumId || "" : ""
    readonly property string playingArtist: {
        var one = albums.find(function (a) { return a.id === playing })
        return one ? one.artist : ""
    }

    // Another window has the artist of what plays.
    readonly property bool marked: albums.some(function (a) { return a.artist === playingArtist && a.id !== playing })

    // What was rung: {id, ids, before, keys, sounded}; null: nothing, or another queue since.
    // `sounded`: the key of the song heard last, 0: none.
    property var rung: Block.recall()
    // The song of the queue is the last one that can play.
    readonly property bool atEnd: {
        var at = entries.findIndex(function (e) { return e.key === queue.playing })
        return at >= 0 && entries.slice(at + 1).every(function (e) { return e.broken })
    }
    // The queue is silent and waits: stopped, or under another mode's scene.
    readonly property bool waiting: typeof queue.waits === "number"
    // The album rung is over and nothing follows: its last song was heard, and none sounds.
    readonly property bool silent: rung !== null && rung.sounded === queue.playing && song === null
        && onAir === null && !waiting && atEnd

    // The album on the board, with its songs.
    property var shown: null
    // The album asked for, and the song it starts at; below 0: only to look at.
    property var wanted: null

    // Albums heard since the page opened: the server's days are older.
    property var heard: ({})

    property string picked: ""
    readonly property string selected: house.has(picked) ? picked : house.has(playing) ? playing : house.firstId
    // The keys are in use: the chosen window shows a ring and its tip.
    property bool keyed: false

    property real now: Date.now() / 1000
    property real clock: Date.now()
    readonly property real forcedHour: window && window.arg ? Number(window.arg("--hour", "-1")) : -1
    readonly property real hour: forcedHour >= 0 ? forcedHour
        : new Date(clock).getHours() + new Date(clock).getMinutes() / 60
    readonly property string act: window && window.arg ? window.arg("--act", "") : ""
    property bool acted: false

    // ---- the windows --------------------------------------------------------------------

    function lightOf(album) {
        var last = silent && rung.id === album.id
        return album.id === playing || heard[album.id] || last ? 1 : Block.light(album.lastDays)
    }

    function agoText(album) {
        var past = Block.ago(heard[album.id] ? 0 : album.lastDays)
        var n = past.n
        switch (past.unit) {
        case "never":
            return t("noch nie gehört", "never heard")
        case "today":
            return t("zuletzt heute", "last heard today")
        case "yesterday":
            return t("zuletzt gestern", "last heard yesterday")
        case "days":
            return t("zuletzt vor %1 Tagen", "last heard %1 days ago").arg(n)
        case "weeks":
            return t("zuletzt vor %1 Wochen", "last heard %1 weeks ago").arg(n)
        case "months":
            return t("zuletzt vor " + Lang.count(n, "Monat", "Monaten"), "last heard " + Lang.count(n, "month", "months") + " ago")
        }
        return t("zuletzt vor %1 Jahren", "last heard %1 years ago").arg(n)
    }

    function yearText(album) {
        var year = Block.yearOf(album)
        return year > 0 ? String(year) : t("ohne Jahr", "no year")
    }

    // ---- ringing ------------------------------------------------------------------------

    function ask(id, at) {
        wanted = { id: id, at: at }
        door.request = app.loadAlbum(id)
    }

    // Whether the queue is this album and nothing else, paused or stopped.
    function haltedAt(id) {
        // Behind an internet radio it waits as behind a stop.
        var stands = waiting ? song === null : song !== null && paused
        return stands && entries.length > 0 && entries.every(function (e) { return e.song.albumId === id })
    }

    // A window pressed. An album that plays or halts is never started over; a song of it in
    // a mixed queue that halts, or in another mode's scene, is not the album.
    function press(album) {
        picked = album.id
        var halted = haltedAt(album.id)
        if (!halted && (album.id !== playing || paused || waiting)) {
            ask(album.id, 0)
            return
        }
        if (halted) {
            // `resume` alone would go on with the station.
            if (onAir) {
                app.leaveLive()
            }
            app.resume()
        }
        if (!shown || shown.id !== album.id) {
            ask(album.id, -1)
        }
    }

    // A song on the board: the album goes on from there to its end.
    function pick(index) {
        if (!shown) {
            return
        }
        if (rung === null || rung.id !== shown.id || rung.keys === null || silent) {
            start(shown, index)
            return
        }
        // Not heard yet, also when it is the song heard before.
        changed({ sounded: 0 })
        app.jump(entries[index].key)
    }

    // The album in place of the queue, to its end; a repeat would have no end.
    function start(album, at) {
        var ids = album.songs.map(function (s) { return s.id })
        if (ids.length === 0) {
            return
        }
        if (status.repeat && status.repeat !== "off") {
            app.repeat("off")
        }
        rung = { id: album.id, ids: ids, before: queueKeys(), keys: null, sounded: 0 }
        app.playFrom(JSON.stringify(ids), at, "stop", "never")
    }

    function intoTheDark() {
        var known = albums.map(function (a) { return heard[a.id] ? Object.assign({}, a, { lastDays: 0 }) : a })
        var one = Block.somewhereDark(known, playing, Math.random())
        if (!one) {
            return
        }
        picked = one.id
        house.show(one.id)
        ask(one.id, 0)
    }

    function queueKeys() {
        return entries.map(function (e) { return e.key }).join()
    }

    function changed(patch) {
        rung = Object.assign({}, rung, patch)
    }

    // Keeps `rung` true to the queue: it is the queue the ring made, or nothing.
    function follow() {
        if (rung === null) {
            return
        }
        if (rung.keys === null) {
            var made = entries.map(function (e) { return e.song.id }).join() === rung.ids.join()
            if (!made || queueKeys() === rung.before) {
                return
            }
            changed({ keys: queueKeys() })
        } else if (queueKeys() !== rung.keys) {
            rung = null
            return
        }
        // From `status` itself: `song` may not have followed it yet.
        var at = entries.find(function (e) { return e.key === queue.playing })
        var heardNow = !!status.song && typeof queue.waits !== "number"
            && !!at && status.song.id === at.song.id
        if (heardNow && rung.sounded !== at.key) {
            changed({ sounded: at.key })
        }
    }

    // Opened again with the ring still the queue: an album that played out meanwhile is over.
    function comeBack() {
        if (rung === null || rung.keys !== queueKeys()) {
            return
        }
        if (rung.sounded && song === null && !waiting && atEnd) {
            changed({ sounded: queue.playing })
        }
    }

    // ---- the board's words --------------------------------------------------------------

    // The song the queue is at and all after it failed.
    function unloadable() {
        var at = entries.findIndex(function (e) { return e.key === queue.playing })
        return entries.slice(Math.max(0, at)).every(function (e) { return e.broken })
    }

    function statusText() {
        if (!shown) {
            return ""
        }
        if (rung === null || rung.id !== shown.id) {
            return shown.id === playing && !waiting
                ? t("Läuft schon. Ein Lied antippen: ab dort bis zum Ende, dann Stille.",
                    "Already on. Tap a song: from there to the end, then silence.")
                : ""
        }
        return ringText()
    }

    function stationText() {
        var words = waiting ? t("Ein Sender %1, das Album wartet.", "A station %1, the album waits.")
            : t("Ein Sender %1.", "A station %1.")
        return words.arg(Radio.is(onAir, Lang.de))
    }

    // The words for the album rung: how far it is from the silence.
    function ringText() {
        if (onAir) {
            return stationText()
        }
        if (rung.keys !== null && song === null && unloadable()) {
            return entries.every(function (e) { return e.broken })
                ? t("Keins der Lieder lässt sich laden.", "None of its songs can be loaded.")
                : t("Der Rest lässt sich nicht laden.", "The rest cannot be loaded.")
        }
        if (silent) {
            return t("Stille.", "Silence.")
        }
        if (rung.keys === null || (!waiting && (song === null || !rung.sounded))) {
            return t("Die Tür geht auf …", "The door opens …")
        }
        // Where it waits counts, not what sings over it.
        var left = waiting ? Block.left(entries, queue.playing, queue.waits, 0)
            : Block.left(entries, queue.playing, status.position || 0, status.length)
        left /= Tempo.ratio(status)
        var minutes = Math.max(1, Math.round(left / 60))
        if (waiting || !sounding) {
            return t("Angehalten · noch %1 min bis zur Stille", "Halted · %1 min left to the silence").arg(minutes)
        }
        return t("Noch %1 min · Stille um %2", "%1 min left · silence at %2")
            .arg(minutes).arg(Qt.formatTime(new Date((now + left) * 1000), "hh:mm"))
    }

    // ---- screenshots --------------------------------------------------------------------

    function perform() {
        if (act === "" || acted || albums.length === 0) {
            return
        }
        acted = true
        // The one at the middle of the list: not the first window of the house.
        var one = albums[Math.floor(albums.length / 2)]
        picked = one.id
        ask(one.id, act === "end" ? -2 : 0)
    }

    function nearTheEnd() {
        if (act !== "end" || !song || rung === null || song.id !== rung.ids[rung.ids.length - 1]) {
            return
        }
        var at = (status.length || 0) - shownTailS
        if (at > 0 && (status.position || 0) < at - shownTailS) {
            app.seek(at)
        }
    }

    // ---- what changes -------------------------------------------------------------------

    onEntriesChanged: follow()
    onStatusChanged: {
        now = Date.now() / 1000
        follow()
        nearTheEnd()
    }
    onPlayingChanged: {
        if (playing !== "" && !heard[playing]) {
            var more = Object.assign({}, heard)
            more[playing] = true
            heard = more
        }
    }
    onRungChanged: Block.remember(rung)
    Component.onCompleted: {
        load.request = app.loadAlbums("name", pageSize, 0)
        if (rung !== null) {
            ask(rung.id, -1)
            follow()
            comeBack()
        }
        house.forceActiveFocus()
    }

    Timer {
        interval: page.tickMs
        running: page.visible && page.sounding
        repeat: true
        onTriggered: page.now = Date.now() / 1000
    }
    Timer {
        interval: page.hourTickMs
        running: page.visible && page.forcedHour < 0
        repeat: true
        onTriggered: page.clock = Date.now()
    }

    // The library, page by page.
    LoadState {
        id: load
        app: page.app
        display: page.albums.length === 0
        emptyTitle: page.t("Noch wohnt hier niemand", "Nobody lives here yet")
        emptyText: page.t("Sobald Navidrome Alben hat, ziehen sie ein.", "Albums move in as soon as Navidrome has some.")
        onFinished: function (kind, outcome) {
            if (outcome !== "ok") {
                return
            }
            var part = JSON.parse(page.app.albums)
            page.albums = page.offset === 0 ? part : page.albums.concat(part)
            if (part.length === page.pageSize) {
                page.offset = page.albums.length
                request = page.app.loadAlbums("name", page.pageSize, page.offset)
            }
            page.perform()
        }
    }

    // One album's songs.
    LoadState {
        id: door
        app: page.app
        display: false
        onFinished: function (kind, outcome) {
            var one = outcome === "ok" ? JSON.parse(page.app.shelf)[0] : null
            if (!one || !page.wanted || one.id !== page.wanted.id) {
                return
            }
            var at = page.wanted.at
            page.wanted = null
            page.shown = one
            // -2: the last song, for the picture of the silence.
            if (at === -2) {
                page.start(one, one.songs.length - 1)
            } else if (at >= 0) {
                page.start(one, at)
            }
        }
    }

    Item {
        id: stage
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: legend.top }

        BlockHouse {
            id: house
            objectName: "house"
            host: page
            visible: page.albums.length > 0
            width: page.narrow ? parent.width : parent.width - page.boardWidth
            height: page.narrow ? parent.height - board.height : parent.height
            focus: true
        }
        BlockBoard {
            id: board
            objectName: "board"
            host: page
            visible: page.albums.length > 0
            failed: door.phase === "failed" ? door.reason : ""
            x: page.narrow ? 0 : house.width
            y: page.narrow ? house.height : 0
            width: page.narrow ? parent.width : page.boardWidth
            height: !page.narrow ? parent.height
                : page.shown ? Math.min(page.boardOpen, Math.round(parent.height * page.boardShare))
                : page.boardShut
        }
    }

    KanteLegend {
        id: legend
        visible: page.albums.length > 0
        anchors {
            left: parent.left; right: parent.right; bottom: parent.bottom
            leftMargin: page.margin; rightMargin: page.margin; bottomMargin: KanteStyle.unit(8)
        }
        topPadding: KanteStyle.unit(8)
        model: {
            var yellow = KanteStyle.stageLabelColor("yellow")
            var keys = [
                { color: yellow, text: page.t("leuchtet: kürzlich gehört", "lit: heard lately") },
                { color: "#171b2a", text: page.t("dunkel: lange nicht oder nie", "dark: long ago or never") },
                { color: yellow, marker: "ring", text: page.t("Rahmen: läuft", "frame: playing") }
            ]
            if (page.marked) {
                keys.push({ color: KanteStyle.stageLabelColor("cyan"), marker: "line", text: page.t("Strich: gleicher Künstler", "line: same artist") })
            }
            return keys
        }
    }
}
