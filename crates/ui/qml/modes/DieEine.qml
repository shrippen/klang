import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import QtCore
import Kante
import "../scroll.js" as Scroll
import ".."
import "../time.js" as Time

// Die Eine: one album a day, picked from the date. A poster with the cover, the date, side A
// and side B. The needle starts the record where today stopped, or lifts it. No skipping,
// no other album; tomorrow brings another. The past seven days are over.
// The record slides out of its sleeve and turns (shaders/dieeine-vinyl.frag); the tonearm
// follows the tracks. When side B ends the needle stays in the run-out groove and similar
// songs play on until the person pauses: the record is over, the music is not.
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
    // The stage is the sleeve (a square, side c) and the record that slides out of its right.
    readonly property real stageRatio: 1.52
    readonly property real recordSize: 0.94
    readonly property real slideOut: 0.55
    readonly property real spinSpeed: 1.6
    readonly property int glowScale: 4
    readonly property int slideMs: 1100
    readonly property int armMs: 1000
    readonly property int followMs: 400
    readonly property real swingDegrees: 6
    // The lifted arm hangs straight down from its base, just clear of the record.
    readonly property real restDegrees: 90
    readonly property int spinUpMs: 1400
    readonly property int beatMs: 380
    readonly property real grooveOuter: 0.95
    readonly property real grooveInner: 0.40
    readonly property real runOut: 0.37

    property var albums: []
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
    // The record is over but the music goes on with what sounds alike.
    readonly property bool runningOut: over && song !== null
    readonly property bool armOn: needleDown || (runningOut && !paused)
    // 0..1 across the grooves: finished tracks plus the part of the playing one.
    readonly property real groove: {
        if (over) {
            return 1
        }
        var here = playingIndex >= 0 && status.length > 0 ? Math.min(1, status.position / status.length) : 0
        return songs.length > 0 ? (Math.max(progress, playingIndex) + here) / songs.length : 0
    }
    property real beat: 0
    property real spin: 0
    property real spinning: armOn ? 1 : 0
    Behavior on spinning { NumberAnimation { duration: page.spinUpMs; easing.type: Easing.InOutQuad } }

    FrameAnimation {
        running: page.spinning > 0.001 && page.visible
        onTriggered: page.spin += frameTime * page.spinSpeed * page.spinning
    }
    Connections {
        target: page.app
        function onBeatsChanged() {
            beatFall.restart()
        }
    }
    NumberAnimation {
        id: beatFall
        target: page
        property: "beat"
        from: 1
        to: 0
        duration: page.beatMs
        easing.type: Easing.OutCubic
    }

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
        app.playList(JSON.stringify(ids.slice(progress)), 0, "next")
    }

    // Remembers where today stopped; when the last track ends the day is over.
    onPlayingIndexChanged: {
        if (playingIndex >= 0) {
            progress = playingIndex
        } else if (lastIndex === songs.length - 1 && songs.length > 0 && !status.paused && !status.ambience) {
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
        load.request = app.loadShelf("name", shelfSize)
    }

    // The shelf is ours once the load that began here has finished. A failed load leaves the
    // `shelf` as an earlier load left it: the mode must not read it, and shows the failure.
    LoadState {
        id: load
        app: page.app
        emptyTitle: page.t("Keine Platte für heute", "No record for today")
        emptyText: page.t("Die Bibliothek hat noch keine Alben. Sobald sie welche hat, bestimmt der Kalender eines.", "The library has no albums yet. Once it has, the calendar picks one.")
        onFinished: function (kind, outcome) {
            if (outcome === "failed") {
                return
            }
            page.albums = JSON.parse(page.app.shelf)
            if (page.window.arg("--act", "") === "needle") {
                page.needle()
            }
        }
    }

    // One bar of the little equalizer, rising from the bottom of its row.
    component Bar: Item {
        property real value: 0
        width: KanteStyle.unit(3)
        height: KanteStyle.unit(18)
        Rectangle {
            width: parent.width
            height: KanteStyle.unit(4) + Math.min(1, parent.value) * KanteStyle.unit(14)
            anchors.bottom: parent.bottom
            color: KanteStyle.focusColor
        }
    }

    KanteScrollArea {
        id: scroller
        objectName: "poster"
        wheelLines: Qt.styleHints.wheelScrollLines
        lineHeight: Scroll.LINE
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
        visible: page.album !== null

        GridLayout {
            id: poster
            width: parent.width
            columns: width >= page.wideAt ? 2 : 1
            columnSpacing: KanteStyle.unit(32)
            rowSpacing: KanteStyle.unit(24)

            // The sleeve with its cover, the record that slides out of it and the tonearm.
            Item {
                id: stage
                Layout.alignment: Qt.AlignTop
                Layout.preferredWidth: Math.min(page.coverMax * page.stageRatio, poster.columns === 2 ? (poster.width - poster.columnSpacing) / 2 : poster.width)
                Layout.preferredHeight: Layout.preferredWidth / page.stageRatio

                readonly property real c: width / page.stageRatio
                readonly property bool out: page.armOn || (page.progress > 0 && !page.over)
                property real slide: out ? 1 : 0
                Behavior on slide { NumberAnimation { duration: page.slideMs; easing.type: Easing.OutBack } }

                readonly property real recordD: c * page.recordSize
                readonly property point centre: Qt.point(c * (0.5 + page.slideOut * slide), c / 2)
                readonly property point pivot: Qt.point(c * 1.5, c * 0.1)
                readonly property real armLength: c * 0.62
                // The arm's angle (degrees) that puts its tip on the groove at radius `frac` of the record.
                function armAt(frac) {
                    var r = frac * recordD / 2
                    var dx = centre.x - pivot.x
                    var dy = centre.y - pivot.y
                    var dist = Math.sqrt(dx * dx + dy * dy)
                    if (dist === 0) {
                        return 0
                    }
                    var cosine = (armLength * armLength + dist * dist - r * r) / (2 * armLength * dist)
                    return (Math.atan2(dy, dx) - Math.acos(Math.max(-1, Math.min(1, cosine)))) * 180 / Math.PI
                }
                readonly property real grooveFrac: page.over ? page.runOut : page.grooveOuter - page.groove * (page.grooveOuter - page.grooveInner)
                readonly property real restAngle: page.restDegrees
                readonly property real armTarget: page.armOn ? armAt(grooveFrac) : restAngle
                property real armAngle: armTarget
                // A long swing takes its time; following the grooves is a slow glide.
                Behavior on armAngle {
                    NumberAnimation {
                        duration: Math.abs(stage.armTarget - stage.armAngle) > page.swingDegrees ? page.armMs : page.followMs
                        easing.type: Easing.InOutCubic
                    }
                }

                // Light under the record, swelling with the music.
                ShaderEffect {
                    x: stage.centre.x - width / 2
                    y: stage.centre.y - height / 2
                    width: stage.c * 2.4
                    height: stage.c * 2.4
                    visible: stage.out
                    property real level: page.alive ? page.app.level : 0
                    property real beat: page.alive ? page.beat : 0
                    property real strength: stage.slide
                    property real aspect: 1
                    property point centre: Qt.point(0.5, 0.5)
                    property color tone: cover.ground
                    // Soft light: drawn at a quarter of the size and scaled up, which is cheap.
                    layer.enabled: true
                    layer.smooth: true
                    layer.textureSize: Qt.size(width / page.glowScale, height / page.glowScale)
                    fragmentShader: "qrc:/klang/shaders/dieeine-glow.frag.qsb"
                }

                ShaderEffect {
                    id: vinyl
                    x: stage.centre.x - width / 2
                    y: stage.centre.y - height / 2
                    width: stage.recordD
                    height: stage.recordD
                    property real spin: page.spin
                    property real tracks: page.songs.length
                    property real played: page.groove
                    property real glow: page.armOn ? page.beat * 0.6 + page.app.level * 0.4 : 0
                    property real light: page.armOn ? 1 : 0.5
                    property color label: cover.ground
                    property color ink: Qt.darker(cover.ground, 2.6)
                    layer.enabled: true
                    fragmentShader: "qrc:/klang/shaders/dieeine-vinyl.frag.qsb"
                }

                // The tonearm: base, arm with the head at its tip, counterweight behind.
                Item {
                    x: stage.pivot.x
                    y: stage.pivot.y - height / 2
                    width: stage.armLength
                    height: KanteStyle.unit(5)
                    rotation: stage.armAngle
                    transformOrigin: Item.Left
                    opacity: Math.min(1, stage.slide * 2)
                    Rectangle {
                        anchors.fill: parent
                        radius: height / 2
                        color: KanteStyle.mutedTextColor
                    }
                    Rectangle {
                        x: parent.width - width
                        y: -height / 4
                        width: KanteStyle.unit(18)
                        height: KanteStyle.unit(11)
                        color: KanteStyle.strongTextColor
                    }
                    Rectangle {
                        x: -width * 0.7
                        y: -height / 4
                        width: KanteStyle.unit(14)
                        height: KanteStyle.unit(14)
                        radius: width / 2
                        color: KanteStyle.strongTextColor
                    }
                }
                Rectangle {
                    x: stage.pivot.x - width / 2
                    y: stage.pivot.y - height / 2
                    width: KanteStyle.unit(18)
                    height: width
                    radius: width / 2
                    color: KanteStyle.frameColor
                    border.width: KanteStyle.lineWidth
                    border.color: KanteStyle.mutedTextColor
                    opacity: Math.min(1, stage.slide * 2)
                }

            // The cover, drawn from the album's data: its colour, a few shapes, its name.
            Item {
                id: cover
                width: stage.c
                height: stage.c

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
                            textFormat: Text.PlainText
                            width: parent.width
                            text: page.album ? page.album.name : ""
                            color: KanteStyle.strongTextColor
                            font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 1.6)
                            elide: Text.ElideRight
                        }
                        QQC2.Label {
                            textFormat: Text.PlainText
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
                ShaderEffect {
                    anchors.fill: parent
                    property real time: page.armOn ? page.spin : 0
                    property real shine: page.armOn ? 1 : 0.5
                    property size size: Qt.size(width, height)
                    layer.enabled: true
                    fragmentShader: "qrc:/klang/shaders/dieeine-cover.frag.qsb"
                }
            }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: KanteStyle.unit(8)

                QQC2.Label {
                    textFormat: Text.PlainText
                    text: Qt.formatDate(page.now, "dd.MM.")
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 5)
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: page.album ? page.album.name : ""
                    color: KanteStyle.strongTextColor
                    font: KanteStyle.headingFont(KanteStyle.defaultFont.pointSize * 2)
                    wrapMode: Text.WordWrap
                }
                QQC2.Label {
                    textFormat: Text.PlainText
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
                            // How far the song has come.
                            Rectangle {
                                width: parent.width * (page.status.length > 0 ? Math.min(1, page.status.position / page.status.length) : 0)
                                height: parent.height
                                color: KanteStyle.tintHighlightColor
                                visible: row.on
                            }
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
                                    textFormat: Text.PlainText
                                    text: (row.index < page.sideA ? "A" : "B") + (row.index < page.sideA ? row.index + 1 : row.index - page.sideA + 1)
                                    color: KanteStyle.mutedTextColor
                                    font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, false)
                                }
                                QQC2.Label {
                                    textFormat: Text.PlainText
                                    Layout.fillWidth: true
                                    text: row.modelData.title
                                    color: row.on ? KanteStyle.strongTextColor : KanteStyle.textColor
                                    font.bold: row.on
                                    font.strikeout: row.done
                                    elide: Text.ElideRight
                                }
                                // Three bars of the music's low, mid and high while this song plays.
                                Row {
                                    visible: row.on && !page.paused
                                    spacing: KanteStyle.unit(2)
                                    Layout.alignment: Qt.AlignVCenter
                                    Layout.preferredHeight: KanteStyle.unit(18)
                                    Bar { value: page.app.low }
                                    Bar { value: page.app.mid }
                                    Bar { value: page.app.high }
                                }
                                QQC2.Label {
                                    textFormat: Text.PlainText
                                    text: Time.clock(row.modelData.duration)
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
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    text: page.t(
                        "Heute gibt es diese eine Platte. Kein Überspringen, keine andere. Morgen kommt eine neue, und du erfährst nicht vorher, welche.",
                        "Today there is this one record. No skipping, no other. Tomorrow brings a new one, and you do not learn which beforehand.")
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.smallFont
                    wrapMode: Text.WordWrap
                }
                // The record is over; what sounds alike plays on, so the room is never silent.
                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    Layout.topMargin: KanteStyle.unit(8)
                    visible: page.runningOut
                    text: page.t(
                        "Auslaufrille: Die Platte ist zu Ende, die Nadel bleibt liegen und Ähnliches läuft weiter, bis du pausierst.",
                        "Run-out groove: the record is over, the needle stays down and similar songs play on until you pause.")
                    color: KanteStyle.strongTextColor
                    wrapMode: Text.WordWrap
                }
                NowLine {
                    objectName: "nowLine"
                    Layout.fillWidth: true
                    // Where it stands in what scrolls: in the column, the column in the poster.
                    readonly property real inPoster: parent.y + y
                    inSight: inPoster < scroller.contentY + scroller.height && inPoster + height > scroller.contentY
                    visible: page.runningOut
                    status: page.status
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
                                textFormat: Text.PlainText
                                Layout.fillWidth: true
                                text: Qt.locale().toString(past.day, "ddd d.M.")
                                color: KanteStyle.mutedTextColor
                                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, true)
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
                                Layout.fillWidth: true
                                text: past.album ? past.album.name : ""
                                color: KanteStyle.mutedTextColor
                                font: KanteStyle.smallFont
                                elide: Text.ElideRight
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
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
}
