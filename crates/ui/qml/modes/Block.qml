import QtQuick
import Kante
import ".."
import "block.js" as Block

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

    // What was rung: {id, ids, before, keys, started}; null: nothing, or another queue since.
    property var rung: Block.recall()
    // The song of the queue is the last one that can play.
    readonly property bool atEnd: {
        var at = entries.findIndex(function (e) { return e.key === queue.playing })
        return at >= 0 && entries.slice(at + 1).every(function (e) { return e.broken })
    }
    // The album rung is over and nothing follows.
    readonly property bool silent: rung !== null && rung.started && song === null
        && queue.waits === null && atEnd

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
        return album.id === playing || heard[album.id] ? 1 : Block.light(album.lastDays)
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
            return t("zuletzt vor %1 Monaten", "last heard %1 months ago").arg(n)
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

    // A window pressed. One that sounds is never started over.
    function press(album) {
        picked = album.id
        if (album.id !== playing) {
            ask(album.id, 0)
            return
        }
        if (paused && rung !== null && rung.id === album.id) {
            app.resume()
            return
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
        rung = { id: album.id, ids: ids, before: queueKeys(), keys: null, started: false }
        app.playFrom(JSON.stringify(ids), at, "stop")
    }

    function intoTheDark() {
        var one = Block.somewhereDark(albums, playing, Math.random())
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
        if (!rung.started && playing === rung.id) {
            changed({ started: true })
        }
    }

    // ---- the board's words --------------------------------------------------------------

    function statusText() {
        if (!shown) {
            return ""
        }
        if (rung === null || rung.id !== shown.id) {
            return shown.id === playing
                ? t("Läuft schon. Ein Lied antippen: ab dort bis zum Ende, dann Stille.",
                    "Already on. Tap a song: from there to the end, then silence.")
                : ""
        }
        if (silent) {
            return t("Stille.", "Silence.")
        }
        if (rung.keys === null || !rung.started) {
            return t("Die Tür geht auf …", "The door opens …")
        }
        var left = Block.left(entries, queue.playing, status.position || 0, status.length)
        var minutes = Math.max(1, Math.round(left / 60))
        if (!sounding) {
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
        nearTheEnd()
    }
    onPlayingChanged: {
        follow()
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
            leftMargin: KanteStyle.unit(16); rightMargin: KanteStyle.unit(16); bottomMargin: KanteStyle.unit(8)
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
