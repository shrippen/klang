import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Flur der Jahre: a long hall, one room per year, each holding the album heard most that
// year. The person stands at a year and faces today:
//
//   früher (top)   2019 ▌        ← rooms alternate left and right, 3 m per year
//                        ▐ 2020
//                   2021 ▌
//                     ●  ← you, gaze towards today
//   heute (bottom)
//
// Every room's song loops from its place; the further its year from the listener, the
// duller it sounds (low-pass by distance in years). Walking back makes a year clear again.
// The scene goes out four times a second; the engine glides between.
//
// Loads run one after the other: the history, then one album per year.
//
// Screenshot switch (demo build only): --act back   stands four years back
ModePage {
    id: page

    title: t("Flur der Jahre", "Hall of years")
    thought: t(
        "Erinnerung klingt von hinten. Jedes Jahr ist ein Zimmer im Flur, darin das Album, das du in dem Jahr am meisten gehört hast. Vorn ist heute; was hinter dir liegt, hörst du gedämpft aus der Ferne. Geh zurück, und ein Jahr wird wieder klar.",
        "Memory sounds from behind. Every year is a room in a long hall, holding the album you listened to most that year. Ahead is today; what lies behind you is heard muffled from afar. Walk back, and a year becomes clear again.")
    needs: t(
        "klangs Hörprotokoll je Jahr und Album; ein Stück je Album aus Navidrome. Sound aus der Ferne und von hinten: am besten mit Kopfhörern.",
        "klang's listening log per year and album; one song per album from Navidrome. Sound from afar and from behind: best on headphones.")

    // Space: a year is this many metres of hall; rooms sit this far left or right of it.
    readonly property real yearM: 3
    readonly property real roomX: 2.2
    readonly property real roomGain: 0.9
    // Dullness: lowpass = clearHz / (1 + d^2 * dullness) for d years away, never below floorHz.
    readonly property real clearHz: 16000
    readonly property real dullness: 1.5
    readonly property real floorHz: 300
    // The scene goes out this often; the engine glides over `glideS` between.
    readonly property int sendMs: 250
    readonly property real glideS: 0.4
    readonly property real stepYears: 0.25
    // How near (years) the person must stand to "be at" today, and the act's walk back.
    readonly property real atTodayYears: 0.3
    readonly property int actBackYears: 4
    // A year is at most this tall on screen; the hall is shorter when it has few years.
    readonly property int maxYearPx: KanteStyle.unit(70)
    readonly property int hallPad: KanteStyle.unit(24)
    readonly property int halfHall: KanteStyle.unit(56)
    readonly property int doorW: KanteStyle.unit(12)
    readonly property int doorH: KanteStyle.unit(24)
    // The legend needs this much width to stay clear of the room labels.
    readonly property int legendAt: KanteStyle.unit(960)
    // Rooms this close (years) show their label in full strength.
    readonly property real nearYears: 3

    readonly property string act: window ? window.arg("--act", "") : ""

    // The rooms, oldest first: {year, side, albumId, name, artist, hours, song, why, state}.
    // state: "wait" until the album is loaded, then "ok", "gone" (album not in the library),
    // "empty" (an album without songs) or "failed" (it could not be loaded: a server away, a
    // timeout; `reason` keeps why, as later loads overwrite app.trouble).
    property var rooms: []
    property bool historyFailed: false
    property string waitFor: ""
    property bool seen: false
    property int loading: -1
    property real at: today
    readonly property int oldest: rooms.length > 0 ? rooms[0].year : today
    readonly property int today: Math.max(new Date().getFullYear(), rooms.length > 0 ? rooms[rooms.length - 1].year : 0)
    readonly property int span: Math.max(1, today - oldest)
    readonly property bool atToday: Math.abs(at - today) < atTodayYears
    readonly property var nearest: nearestRoom()
    // The years whose rooms sound: of rooms sharing one song only the nearest one.
    readonly property var voiced: {
        var best = {}
        rooms.forEach(function (r) {
            if (r.state !== "ok") {
                return
            }
            var held = best[r.song.id]
            if (held === undefined || Math.abs(r.year - at) < Math.abs(held - at)) {
                best[r.song.id] = r.year
            }
        })
        var years = {}
        Object.keys(best).forEach(function (id) { years[best[id]] = true })
        return years
    }
    readonly property bool headphones: settings.dsp ? settings.dsp.hearing === "headphones" : false
    // How loud each song id sounds now, from the engine (after strip and place).
    readonly property var heard: {
        var levels = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            levels[voices[i].id] = voices[i].heard
        }
        return levels
    }

    function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)) }

    function walk(year) { at = clamp(year, oldest, today) }

    // The lowpass of a room `years` away: clear near, dull far, like memory.
    function lowpass(years) {
        return Math.max(floorHz, clearHz / (1 + years * years * dullness))
    }

    function nearestRoom() {
        var best = null
        for (var i = 0; i < rooms.length; i++) {
            if (best === null || Math.abs(rooms[i].year - at) < Math.abs(best.year - at)) {
                best = rooms[i]
            }
        }
        return best
    }

    // The rows {year, albumId, album, artist, hours} become one room per year: the album
    // with the most hours that year.
    function build(rows) {
        var top = {}
        rows.forEach(function (row) {
            if (row.albumId !== "" && (!top[row.year] || row.hours > top[row.year].hours)) {
                top[row.year] = row
            }
        })
        return Object.keys(top).map(Number).sort(function (a, b) { return a - b }).map(function (year) {
            var row = top[year]
            return { year: year, side: year % 2 ? 1 : -1, albumId: row.albumId, name: row.album, artist: row.artist, hours: row.hours, song: null, why: "", state: "wait" }
        })
    }

    function albumOf(id) {
        var shelf = app.shelf ? JSON.parse(app.shelf) : []
        for (var i = 0; i < shelf.length; i++) {
            if (shelf[i].id === id) {
                return shelf[i]
            }
        }
        return null
    }

    // The songs of an album in the order a room would like them: the played ones, most
    // played first, then the tracks from the second on (the first is often an intro).
    function ranked(album) {
        var songs = album.songs || []
        var played = songs.filter(function (s) { return (s.plays || 0) > 0 })
            .sort(function (a, b) { return b.plays - a.plays })
        var rest = songs.slice(1).concat(songs.slice(0, 1)).filter(function (s) { return played.indexOf(s) < 0 })
        return played.map(function (s) { return { song: s, why: t("ein viel gespieltes Stück des Albums", "a much played song of the album") } })
            .concat(rest.map(function (s) { return { song: s, why: t("ein Stück des Albums", "a song of the album") } }))
    }

    // The song of a room: the best one of its album that no other room has. An album that
    // gave all its songs away repeats its best one; `voiced` lets only one room sound it.
    function pickSong(album) {
        var taken = {}
        rooms.forEach(function (r) {
            if (r.song) {
                taken[r.song.id] = true
            }
        })
        var all = ranked(album)
        var free = all.filter(function (c) { return !taken[c.song.id] })
        return free.length > 0 ? free[0] : (all.length > 0 ? all[0] : null)
    }

    function setRoom(index, change) {
        var next = rooms.slice()
        next[index] = Object.assign({}, next[index], change)
        rooms = next
    }

    // Loads the album of room `index`; the next one follows in `loaded`.
    function loadFrom(index) {
        if (index >= rooms.length) {
            loading = -1
            waitFor = ""
            return
        }
        loading = index
        waitFor = "album"
        app.loadAlbum(rooms[index].albumId)
    }

    function loaded(what) {
        if (what === "history") {
            historyFailed = app.failed === what
            waitFor = ""
            if (historyFailed) {
                return
            }
            rooms = build(app.history ? JSON.parse(app.history) : [])
            at = act === "back" ? Math.max(oldest, today - actBackYears) : today
            loadFrom(0)
            return
        }
        var failed = app.failed === what
        var album = failed ? null : albumOf(rooms[loading].albumId)
        var found = album ? pickSong(album) : null
        var missing = failed ? { state: "failed", reason: app.trouble }
            : album ? { state: "empty" } : { state: "gone" }
        setRoom(loading, found ? { song: found.song, why: found.why, state: "ok" } : missing)
        loadFrom(loading + 1)
    }

    // Four times a second: every room at its place relative to the listener, its lowpass
    // by distance in years; then off to the engine.
    function send() {
        var parts = []
        rooms.forEach(function (r) {
            if (r.state !== "ok" || !voiced[r.year]) {
                return
            }
            var d = r.year - at
            parts.push({
                id: r.song.id,
                gain: roomGain,
                place: { x: r.side * roomX, y: d * yearM, z: 0 },
                strip: { lowpass: lowpass(Math.abs(d)) }
            })
        })
        if (parts.length > 0) {
            app.scene(JSON.stringify(parts), glideS)
        }
    }

    Component.onCompleted: {
        waitFor = "history"
        app.loadHistory()
    }

    // The load that was asked for is done when `busy` goes from it back to empty.
    Connections {
        target: page.app
        function onBusyChanged() {
            if (page.waitFor === "") {
                return
            }
            if (page.app.busy === page.waitFor) {
                page.seen = true
                return
            }
            if (page.app.busy !== "" || !page.seen) {
                return
            }
            page.seen = false
            page.loaded(page.waitFor)
        }
    }

    Timer {
        interval: page.sendMs
        running: page.rooms.length > 0 && !page.paused
        repeat: true
        triggeredOnStart: true
        onTriggered: page.send()
    }

    // One room: a door in the wall and its year and album beside it. It glows with the
    // level heard; a tap walks there.
    component Room: Item {
        id: room

        required property var host
        required property Item corridor
        required property var info
        readonly property real near: Math.max(0, 1 - Math.abs(info.year - host.at) / host.nearYears)
        readonly property real level: info.state === "ok" && host.voiced[info.year] ? (host.heard[info.song.id] || 0) : 0
        readonly property bool leftSide: info.side < 0
        readonly property string words: info.state === "gone"
            ? host.t(info.year + ": " + info.name + " liegt nicht mehr in der Bibliothek",
                     info.year + ": " + info.name + " is no longer in the library")
            : info.state === "failed"
            ? host.t(info.year + ": " + info.name + " ließ sich nicht laden",
                     info.year + ": " + info.name + " could not be loaded")
            : info.state === "empty"
            ? host.t(info.year + ": " + info.name + " hat keine Stücke",
                     info.year + ": " + info.name + " has no songs")
            : info.state === "ok" && !host.voiced[info.year]
                ? host.t(info.year + ": " + info.name + " (" + info.artist + "), stumm: sein Stück klingt im nächsten Raum desselben Albums",
                         info.year + ": " + info.name + " (" + info.artist + "), silent: its song sounds in the nearest room of the same album")
                : info.year + ": " + info.name + " (" + info.artist + ")"

        // The door's centre is on the wall, at the year.
        x: leftSide ? -host.halfHall - width : host.halfHall
        y: corridor.yPx(info.year) - host.doorH / 2
        width: corridor.sideRoom
        height: host.doorH

        Rectangle {
            id: door
            x: room.leftSide ? room.width - room.host.doorW : 0
            width: room.host.doorW
            height: room.host.doorH
            color: KanteStyle.focusColor
            opacity: 0.15 + room.near * 0.6 + Math.min(1, room.level * 3) * 0.25
        }
        QQC2.Label {
            x: room.leftSide ? 0 : room.host.doorW + KanteStyle.unit(8)
            width: room.width - room.host.doorW - KanteStyle.unit(8)
            height: parent.height
            horizontalAlignment: room.leftSide ? Text.AlignRight : Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            text: room.info.year + " · " + room.info.name
            color: room.near > 0.3 ? KanteStyle.strongTextColor : KanteStyle.mutedTextColor
            font.bold: room.near > 0.7
            elide: Text.ElideRight
        }
        KanteHoverTip { text: room.words }
        TapHandler { onTapped: room.host.walk(room.info.year) }
    }

    Item {
        id: hall
        anchors { fill: parent; bottomMargin: bar.height + KanteStyle.unit(24) }
        visible: page.rooms.length > 0
        activeFocusOnTab: true
        focus: true
        Accessible.role: Accessible.Pane
        Accessible.name: page.t("Flur von oben: heute unten, frühere Jahre darüber. Pfeil hoch und runter geht durch die Jahre.",
                                "Hall from above: today at the bottom, earlier years above. Arrow up and down walk through the years.")
        Keys.onUpPressed: page.walk(page.at - page.stepYears)
        Keys.onLeftPressed: page.walk(page.at - page.stepYears)
        Keys.onDownPressed: page.walk(page.at + page.stepYears)
        Keys.onRightPressed: page.walk(page.at + page.stepYears)
        Keys.onPressed: function (e) {
            if (e.key === Qt.Key_Home) {
                page.walk(page.oldest)
            } else if (e.key === Qt.Key_End) {
                page.walk(page.today)
            }
        }

        // The hall's length on screen and the year to pixel map: old years top, today bottom.
        readonly property real labelRoom: KanteStyle.unit(24)
        readonly property real hallH: Math.min(height - labelRoom * 2 - page.hallPad * 2, page.span * page.maxYearPx)
        readonly property real hallTop: (height - hallH) / 2
        readonly property real sideRoom: Math.max(0, width / 2 - page.halfHall - KanteStyle.unit(8))

        function yPx(year) { return hallTop + (year - page.oldest) / page.span * hallH }

        function setFrom(y) { page.walk(page.oldest + (y - hallTop) / hallH * page.span) }

        // Everything in the hall is drawn around its centre line.
        Item {
            id: plan
            x: hall.width / 2
            width: 0
            height: hall.height

            Rectangle {
                x: -page.halfHall
                y: hall.hallTop - page.hallPad
                width: page.halfHall * 2
                height: hall.hallH + page.hallPad * 2
                color: KanteStyle.sunkenColor
            }
            Rectangle {
                x: -page.halfHall - KanteStyle.lineWidth
                y: hall.hallTop - page.hallPad
                width: KanteStyle.lineWidth
                height: hall.hallH + page.hallPad * 2
                color: KanteStyle.mutedTextColor
            }
            Rectangle {
                x: page.halfHall
                y: hall.hallTop - page.hallPad
                width: KanteStyle.lineWidth
                height: hall.hallH + page.hallPad * 2
                color: KanteStyle.mutedTextColor
            }

            // A tap or drag anywhere in the hall sets where the person stands.
            MouseArea {
                x: -hall.width / 2
                width: hall.width
                height: hall.height
                cursorShape: Qt.SizeVerCursor
                onPressed: function (m) {
                    hall.forceActiveFocus()
                    hall.setFrom(m.y)
                }
                onPositionChanged: function (m) {
                    if (pressed) {
                        hall.setFrom(m.y)
                    }
                }
            }

            Repeater {
                model: page.rooms
                delegate: Room {
                    required property var modelData
                    host: page
                    corridor: hall
                    info: modelData
                }
            }

            // The listener, the gaze towards today (down).
            Item {
                id: me
                y: hall.yPx(page.at)
                Rectangle {
                    x: -width / 2
                    y: -height / 2
                    width: KanteStyle.unit(18)
                    height: width
                    radius: width / 2
                    color: KanteStyle.strongTextColor
                }
                Rectangle {
                    x: -width / 2
                    y: KanteStyle.unit(6)
                    width: KanteStyle.unit(10)
                    height: width
                    rotation: 45
                    color: KanteStyle.strongTextColor
                }
                KanteHoverTip { text: page.t("Du, mit dem Blick nach heute", "You, facing today") }
            }
        }

        KanteSectionLabel {
            anchors { top: parent.top; horizontalCenter: parent.horizontalCenter }
            text: page.t("Früher", "Earlier")
        }
        KanteSectionLabel {
            anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
            text: page.t("Heute", "Today")
        }

        // The key sits on a surface of the theme, so its own colours stay readable.
        Rectangle {
            anchors { right: parent.right; top: parent.top; margins: KanteStyle.unit(12) }
            width: Math.min(legend.implicitWidth, hall.width / 3) + KanteStyle.unit(12)
            height: legend.implicitHeight + KanteStyle.unit(12)
            color: KanteStyle.backgroundColor
            visible: hall.width > page.legendAt

            KanteLegend {
                id: legend
                anchors { fill: parent; margins: KanteStyle.unit(6) }
                model: [
                    { color: KanteStyle.focusColor, text: page.t("Tür: Album des Jahres, heller = klarer", "Door: album of the year, brighter = clearer") },
                    { color: KanteStyle.strongTextColor, marker: "ring", text: page.t("Du, Blick nach heute", "You, facing today") }
                ]
            }
        }

        KanteBrackets { anchors.fill: parent; active: hall.activeFocus }
    }

    // What is near, where the person stands, and the way back.
    ColumnLayout {
        id: bar
        visible: page.rooms.length > 0
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: KanteStyle.unit(16) }
        spacing: KanteStyle.unit(4)

        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: page.atToday ? page.t("Du stehst bei heute.", "You stand at today.")
                : page.t("Du stehst im Jahr " + Math.round(page.at) + ".", "You stand in the year " + Math.round(page.at) + ".")
            color: KanteStyle.mutedTextColor
            font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
        }
        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.nearest !== null
            text: page.nearest ? page.nearest.year + ": " + page.nearest.artist + " · " + page.nearest.name : ""
            color: KanteStyle.strongTextColor
            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.4)
            elide: Text.ElideRight
        }
        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.nearest !== null
            text: !page.nearest ? ""
                : page.nearest.state === "ok"
                    ? page.t("Es klingt: „" + page.nearest.song.title + "“, " + page.nearest.why + ".",
                             "Sounding: “" + page.nearest.song.title + "”, " + page.nearest.why + ".")
                : page.nearest.state === "gone"
                    ? page.t("Dieses Album liegt nicht mehr in der Bibliothek.", "This album is no longer in the library.")
                : page.nearest.state === "failed"
                    ? page.t("Dieses Album ließ sich nicht laden: " + page.nearest.reason, "This album could not be loaded: " + page.nearest.reason)
                : page.nearest.state === "empty"
                    ? page.t("Dieses Album hat keine Stücke.", "This album has no songs.")
                    : page.t("Lädt …", "Loading …")
            color: page.nearest && page.nearest.state !== "ok" && page.nearest.state !== "wait"
                ? KanteStyle.warningColor : KanteStyle.textColor
            elide: Text.ElideRight
        }
        RowLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignHCenter
            Layout.maximumWidth: KanteStyle.unit(560)
            spacing: KanteStyle.unit(8)

            KanteSectionLabel { text: page.t("Früher", "Earlier") }
            QQC2.Slider {
                Layout.fillWidth: true
                from: page.oldest
                to: Math.max(page.today, page.oldest + page.stepYears)
                stepSize: page.stepYears
                value: page.at
                enabled: page.span > 0 && page.oldest < page.today
                onMoved: page.walk(value)
                Accessible.name: page.t("Im Flur gehen: Jahr", "Walk the hall: year")
                QQC2.ToolTip.visible: hovered || pressed
                QQC2.ToolTip.text: Math.round(page.at)
            }
            KanteSectionLabel { text: page.t("Heute", "Today") }
        }
        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: !page.headphones || page.status.binaural === false
            text: !page.headphones
                ? page.t("Mit Kopfhörern hörst du auch hinten: Einstellungen, „Hören über“.",
                         "With headphones you also hear behind you: settings, “Listen on”.")
                : page.t("Dieses Ausgabegerät kann nicht binaural: die Jahre hinter dir klingen nur gedämpft, nicht von hinten.",
                         "This output cannot do binaural: the years behind you sound only dull, not from behind.")
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
            wrapMode: Text.WordWrap
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
        visible: page.rooms.length === 0
        spacing: KanteStyle.unit(12)

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
            visible: running
        }
        KanteEmptyState {
            Layout.fillWidth: true
            visible: page.app.busy === ""
            title: page.historyFailed ? page.t("Hörprotokoll nicht geladen", "Listening log not loaded")
                : page.t("Noch kein Flur", "No hall yet")
            text: page.historyFailed
                ? page.t("Das Hörprotokoll ließ sich nicht laden; oben steht, warum.", "The listening log could not be loaded; the reason is at the top.")
                : page.t("Navidrome kennt nur das letzte Mal, nicht den Verlauf. klang führt deshalb ab jetzt sein eigenes Hörprotokoll. Hör ein paar Monate, dann bekommt jedes Jahr sein Zimmer.",
                         "Navidrome only knows the last play, not the course. So klang keeps its own listening log from now on. Listen for a few months and every year gets its room.")
        }
    }
}
