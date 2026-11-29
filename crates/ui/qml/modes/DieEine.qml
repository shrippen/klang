import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtCore
import Kante
import ".."

// Die Eine: one album a day, picked from the date. A poster with the cover, the date, side A
// and side B. The needle starts the record where today stopped, or lifts it. No skipping,
// no other album; tomorrow brings another. The past seven days are over.
//
// Screenshot switch (demo build only): --act needle   puts the needle down
ModePage {
    id: page

    title: "Die Eine"
    thought: t(
        "Sechzigtausend Titel in der Tasche, und man hört keinem mehr zu. Zuhören braucht Mangel. Eine Platte am Tag, vom Kalender bestimmt: Man kann sie mögen oder nicht, aber man lernt sie kennen. Auswahl ist kein Geschenk, wenn sie das Bleiben verhindert.",
        "Sixty thousand songs in your pocket, and you listen to none. Listening needs scarcity. One record a day, set by the calendar: you may like it or not, but you get to know it. Choice is no gift if it prevents staying.")
    needs: t(
        "Albumliste aus Navidrome und das Datum. Sonst nichts.",
        "The album list from Navidrome and the date. Nothing else.")

    readonly property int shelfSize: 500
    readonly property int pastDays: 7
    readonly property int msPerDay: 86400000
    readonly property int wideAt: KanteStyle.unit(640)
    readonly property int coverMax: KanteStyle.unit(420)
    readonly property int shapeCount: 5
    // Linear congruential generator (Numerical Recipes): the cover's shapes repeat for an album.
    readonly property int lcgMul: 1664525
    readonly property int lcgAdd: 1013904223
    readonly property real lcgRange: 4294967296
    readonly property int hashMul: 0x45d9f3b

    property var albums: []
    property bool waiting: false
    property bool seen: false
    // The track the needle goes down on; the number of tracks when the day is over.
    property int progress: 0
    property int lastIndex: -1

    readonly property date now: new Date()
    readonly property int dayNumber: Math.floor(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / msPerDay)
    readonly property string dayKey: Qt.formatDate(now, "yyyy-MM-dd")
    readonly property var album: albums.length > 0 ? albumOf(dayNumber) : null
    readonly property var songs: album ? album.songs : []
    readonly property var ids: songs.map(function (s) { return s.id })
    readonly property int playingIndex: song ? ids.indexOf(song.id) : -1
    readonly property bool over: songs.length > 0 && progress >= songs.length
    readonly property bool needleDown: playingIndex >= 0 && !status.paused
    readonly property int sideA: Math.ceil(songs.length / 2)

    function hash(n) {
        var h = n | 0
        h = Math.imul(h ^ (h >>> 16), hashMul)
        h = Math.imul(h ^ (h >>> 16), hashMul)
        return (h ^ (h >>> 16)) >>> 0
    }

    // A stable hash of the day over the list, which is sorted by name: the same day, the same album.
    function albumOf(day) {
        return albums[hash(day) % albums.length]
    }

    function mmss(s) {
        var sec = Math.round(s)
        return Math.floor(sec / 60) + ":" + (sec % 60 < 10 ? "0" : "") + (sec % 60)
    }

    function needle() {
        if (over) {
            return
        }
        if (needleDown) {
            app.pause()
            return
        }
        if (playingIndex >= 0) {
            app.resume()
            return
        }
        app.playList(JSON.stringify(ids.slice(progress)), 0)
    }

    // Remembers where today stopped; when the last track ends the day is over.
    onPlayingIndexChanged: {
        if (playingIndex >= 0) {
            progress = playingIndex
        } else if (lastIndex === songs.length - 1 && songs.length > 0 && !status.paused) {
            progress = songs.length
        }
        lastIndex = playingIndex
        store.day = dayKey
        store.done = progress
    }

    Settings {
        id: store
        category: "dieeine"
        location: StandardPaths.writableLocation(StandardPaths.AppConfigLocation) + "/dieeine.conf"
        property string day: ""
        property int done: 0
    }

    Component.onCompleted: {
        progress = store.day === dayKey ? store.done : 0
        waiting = true
        app.loadShelf("name", shelfSize)
    }

    // The shelf is ours once the load that began here has finished.
    Connections {
        target: page.app
        function onBusyChanged() {
            if (!page.waiting) {
                return
            }
            if (page.app.busy === "shelf") {
                page.seen = true
                return
            }
            if (page.app.busy !== "" || !page.seen) {
                return
            }
            page.waiting = false
            page.albums = JSON.parse(page.app.shelf)
            if (page.window.arg("--act", "") === "needle") {
                page.needle()
            }
        }
    }

    KanteScrollArea {
        id: scroller
        anchors { fill: parent; margins: KanteStyle.unit(16) }
        visible: page.album !== null

        GridLayout {
            id: poster
            width: parent.width
            columns: width >= page.wideAt ? 2 : 1
            columnSpacing: KanteStyle.unit(32)
            rowSpacing: KanteStyle.unit(24)

            // The cover, drawn from the album's data: its colour, a few shapes, its name.
            Item {
                id: cover
                Layout.alignment: Qt.AlignTop
                Layout.preferredWidth: Math.min(page.coverMax, poster.columns === 2 ? (poster.width - poster.columnSpacing) / 2 : poster.width)
                Layout.preferredHeight: Layout.preferredWidth

                readonly property color ground: page.album ? KanteStyle.labelColor(KanteStyle.labels[page.hash(seedOf(page.album.id)) % KanteStyle.labels.length]) : KanteStyle.sunkenColor

                function seedOf(text) {
                    var h = 0
                    for (var i = 0; i < text.length; i++) {
                        h = (Math.imul(h, 31) + text.charCodeAt(i)) | 0
                    }
                    return h
                }

                KanteCanvas {
                    id: art
                    anchors.fill: parent
                    repaintOn: [page.album]
                    onWidthChanged: requestPaint()

                    // Circles and bars in the album's seeded places, in label colours and the ground's dark.
                    onPaint: {
                        var ctx = getContext("2d")
                        ctx.reset()
                        if (!page.album) {
                            return
                        }
                        var seed = cover.seedOf(page.album.id) >>> 0
                        function next() {
                            seed = (Math.imul(seed, page.lcgMul) + page.lcgAdd) >>> 0
                            return seed / page.lcgRange
                        }
                        ctx.fillStyle = cover.ground
                        ctx.fillRect(0, 0, width, height)
                        for (var i = 0; i < page.shapeCount; i++) {
                            var other = KanteStyle.labels[(Math.floor(next() * KanteStyle.labels.length)) % KanteStyle.labels.length]
                            ctx.fillStyle = i % 2 ? KanteStyle.backgroundColor : KanteStyle.labelColor(other)
                            var x = next() * width
                            var y = next() * height * 0.7
                            var size = width * (0.15 + next() * 0.4)
                            ctx.beginPath()
                            if (next() < 0.5) {
                                ctx.arc(x, y, size / 2, 0, 2 * Math.PI)
                            } else {
                                ctx.rect(x - size / 2, y - size / 8, size, size / 4)
                            }
                            ctx.fill()
                        }
                    }
                }

                Rectangle {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                    height: parent.height * 0.3
                    color: KanteStyle.backgroundColor
                    Column {
                        anchors { fill: parent; margins: parent.height * 0.12 }
                        QQC2.Label {
                            width: parent.width
                            text: page.album ? page.album.name : ""
                            color: KanteStyle.strongTextColor
                            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.6)
                            elide: Text.ElideRight
                        }
                        QQC2.Label {
                            width: parent.width
                            text: page.album ? page.album.artist : ""
                            color: KanteStyle.mutedTextColor
                            elide: Text.ElideRight
                        }
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    color: "transparent"
                    border.width: KanteStyle.lineWidth
                    border.color: KanteStyle.frameColor
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: KanteStyle.unit(8)

                QQC2.Label {
                    text: Qt.formatDate(page.now, "dd.MM.")
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 5)
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.album ? page.album.name : ""
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 2)
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    Layout.bottomMargin: KanteStyle.unit(8)
                    text: page.album ? page.album.artist + " · " + page.album.year + " · " + page.album.genre : ""
                    color: KanteStyle.mutedTextColor
                    wrapMode: Text.WordWrap
                }

                Repeater {
                    model: page.songs
                    delegate: ColumnLayout {
                        id: row
                        required property var modelData
                        required property int index
                        readonly property bool on: page.playingIndex === index
                        readonly property bool done: index < page.progress && !on
                        Layout.fillWidth: true
                        spacing: 0

                        KanteSectionLabel {
                            Layout.fillWidth: true
                            Layout.topMargin: KanteStyle.unit(8)
                            visible: index === 0 || index === page.sideA
                            text: index < page.sideA ? page.t("Seite A", "Side A") : page.t("Seite B", "Side B")
                            rule: true
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: line.implicitHeight + KanteStyle.unit(12)
                            color: row.on ? KanteStyle.selectionColor : "transparent"
                            Rectangle {
                                width: KanteStyle.unit(4)
                                height: parent.height
                                color: KanteStyle.focusColor
                                visible: row.on
                            }
                            RowLayout {
                                id: line
                                anchors { fill: parent; leftMargin: KanteStyle.unit(12); rightMargin: KanteStyle.unit(8) }
                                spacing: KanteStyle.unit(12)
                                opacity: row.done ? KanteStyle.doneOpacity : 1
                                QQC2.Label {
                                    text: (row.index < page.sideA ? "A" : "B") + (row.index < page.sideA ? row.index + 1 : row.index - page.sideA + 1)
                                    color: KanteStyle.mutedTextColor
                                    font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, false)
                                }
                                QQC2.Label {
                                    Layout.fillWidth: true
                                    text: row.modelData.title
                                    color: row.on ? KanteStyle.strongTextColor : KanteStyle.textColor
                                    font.bold: row.on
                                    font.strikeout: row.done
                                    elide: Text.ElideRight
                                }
                                QQC2.Label {
                                    text: page.mmss(row.modelData.duration)
                                    color: KanteStyle.mutedTextColor
                                    font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, false)
                                }
                            }
                        }
                    }
                }

                KanteButton {
                    Layout.topMargin: KanteStyle.unit(16)
                    emphasis: KanteButton.Emphasis.Primary
                    size: KanteButton.Size.Large
                    raised: true
                    enabled: !page.over
                    text: page.over ? page.t("Für heute zu Ende", "Over for today")
                        : page.needleDown ? page.t("Nadel abheben", "Lift the needle")
                        : page.progress > 0 || page.playingIndex >= 0 ? page.t("Nadel wieder aufsetzen", "Put the needle down again")
                        : page.t("Nadel aufsetzen", "Put the needle down")
                    onClicked: page.needle()
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.t(
                        "Heute gibt es diese eine Platte. Kein Überspringen, keine andere. Morgen kommt eine neue, und du erfährst nicht vorher, welche.",
                        "Today there is this one record. No skipping, no other. Tomorrow brings a new one, and you do not learn which beforehand.")
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.smallFont
                    wrapMode: Text.WordWrap
                }
            }

            // The past seven days: over, not to be played again.
            ColumnLayout {
                Layout.columnSpan: poster.columns
                Layout.fillWidth: true
                spacing: KanteStyle.unit(8)

                KanteSectionLabel {
                    Layout.fillWidth: true
                    text: page.t("Die letzten sieben Tage", "The past seven days")
                    rule: true
                }
                GridLayout {
                    id: week
                    Layout.fillWidth: true
                    readonly property int cell: KanteStyle.unit(110)
                    columns: Math.max(2, Math.min(page.pastDays, Math.floor((width + columnSpacing) / (cell + columnSpacing))))
                    columnSpacing: KanteStyle.unit(8)
                    rowSpacing: KanteStyle.unit(8)

                    Repeater {
                        model: page.pastDays
                        delegate: ColumnLayout {
                            id: past
                            required property int index
                            readonly property date day: new Date(page.now.getFullYear(), page.now.getMonth(), page.now.getDate() - index - 1)
                            readonly property var album: page.album ? page.albumOf(page.dayNumber - index - 1) : null
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            spacing: KanteStyle.unit(2)

                            Rectangle {
                                Layout.fillWidth: true
                                implicitHeight: KanteStyle.unit(34)
                                opacity: KanteStyle.doneOpacity
                                color: past.album ? KanteStyle.labelColor(KanteStyle.labels[page.hash(cover.seedOf(past.album.id)) % KanteStyle.labels.length]) : KanteStyle.sunkenColor
                            }
                            QQC2.Label {
                                Layout.fillWidth: true
                                text: Qt.locale().toString(past.day, "ddd d.M.")
                                color: KanteStyle.mutedTextColor
                                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, true)
                            }
                            QQC2.Label {
                                Layout.fillWidth: true
                                text: past.album ? past.album.name : ""
                                color: KanteStyle.mutedTextColor
                                font: KanteStyle.smallFont
                                elide: Text.ElideRight
                            }
                            QQC2.Label {
                                Layout.fillWidth: true
                                text: page.t("vorbei", "over")
                                color: KanteStyle.mutedTextColor
                                font: KanteStyle.smallFont
                            }
                        }
                    }
                }
            }
        }
    }

    KanteEmptyState {
        anchors.centerIn: parent
        width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
        visible: page.album === null && !page.waiting
        title: page.t("Keine Platte für heute", "No record for today")
        text: page.t("Die Bibliothek hat noch keine Alben. Sobald sie welche hat, bestimmt der Kalender eines.", "The library has no albums yet. Once it has, the calendar picks one.")
    }
}
