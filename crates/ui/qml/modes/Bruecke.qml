import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Bruecke: a map of the library (valence x energy). Tap a start (it plays), tap a target:
// the stepping stones between them play in order, the player mixes them. The path is drawn,
// the stone that sounds is marked. Tap again to start a new path.
//
//   still/laut ^   .   . 3--4
//              |  1--2  .   5   <- stones, numbered in playing order
//              |  .  .    . 6 Ziel
//              +-----------------> dunkel/hell
//
// Screenshot hook (demo build only): --act path picks the darkest, quietest song as start and
// the brightest, loudest as target.
ModePage {
    id: page

    title: t("Brücke", "Bridge")
    thought: t(
        "Wer aufgewühlt ist, wird von einem Schlaflied nicht ruhig; es prallt ab. Musik wirkt, wenn sie einen dort abholt, wo man ist, und von da aus weitergeht. Nicht das einzelne Stück zählt, sondern der Weg: Hier bin ich, dort will ich hin, bau mir die Brücke.",
        "Someone who is agitated is not calmed by a lullaby; it bounces off. Music works when it meets you where you are and goes on from there. Not the single song counts but the way: here I am, there I want to go, build me the bridge.")
    needs: t(
        "Den Pfad zwischen zwei Stücken im Klangraum; AudioMuse kann das schon (Song Path).",
        "The path between two songs in sound space; AudioMuse can already do that (Song Path).")

    // Stones between start and target, and the fade between them.
    readonly property int steps: 5
    readonly property real fadeSeconds: 3
    readonly property real hoverReach: Kirigami.Units.gridUnit * 1.5
    // Room kept inside the frame so a song on the edge is still whole.
    readonly property real inset: Kirigami.Units.gridUnit

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []

    property var from: null
    property var target: null
    // The songs of the path in playing order, the start first.
    property var stones: []
    property var pointed: null
    property string note: ""

    // 0 pick the start, 1 pick the target, 2 the path is playing.
    readonly property int phase: from === null ? 0 : (stones.length === 0 ? 1 : 2)
    readonly property int stone: song ? stones.findIndex(function (s) { return s.id === song.id }) : -1

    function px(s) { return inset + s.valence * (frame.width - 2 * inset) }
    function py(s) { return inset + (1 - s.energy) * (frame.height - 2 * inset) }

    function songAt(x, y) {
        var best = null
        var bestD = hoverReach
        for (var i = 0; i < songs.length; i++) {
            var d = Math.hypot(px(songs[i]) - x, py(songs[i]) - y)
            if (d < bestD) {
                best = songs[i]
                bestD = d
            }
        }
        return best
    }

    function begin(song) {
        from = song
        target = null
        stones = []
        note = ""
        app.play(song.id)
    }

    function build(song) {
        var rest = JSON.parse(app.bridgePath(from.id, song.id, steps))
        if (rest.length === 0) {
            note = t("Zwischen diesen beiden findet sich kein Weg.", "No way was found between these two.")
            return
        }
        target = song
        // Some libraries answer with the start as first stone, some without it.
        var ids = rest[0] === from.id ? rest : [from.id].concat(rest)
        stones = ids.map(function (id) { return songs.find(function (s) { return s.id === id }) }).filter(function (s) { return s })
        note = ""
        app.playList(JSON.stringify(ids), fadeSeconds)
    }

    function choose(song) {
        if (phase === 1 && song && song.id !== from.id) {
            build(song)
            return
        }
        if (phase !== 1 && song) {
            begin(song)
            return
        }
        // Not on a song: after a path this starts over, before it nothing happens.
        if (phase === 2) {
            from = null
            target = null
            stones = []
        }
    }

    function demo() {
        if (act !== "path" || songs.length === 0 || from !== null) {
            return
        }
        var sorted = songs.slice().sort(function (a, b) { return (a.valence + a.energy) - (b.valence + b.energy) })
        begin(sorted[0])
        build(sorted[sorted.length - 1])
    }

    onSongsChanged: demo()
    Component.onCompleted: {
        app.loadCatalog(300)
        demo()
    }

    ColumnLayout {
        anchors { fill: parent; margins: Kirigami.Units.largeSpacing }
        visible: page.songs.length > 0
        spacing: Kirigami.Units.smallSpacing

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Kirigami.Units.smallSpacing

            // Energy axis, read from bottom to top.
            Item {
                Layout.fillHeight: true
                Layout.preferredWidth: yAxis.implicitHeight
                KanteSectionLabel {
                    id: yAxis
                    anchors.centerIn: parent
                    rotation: -90
                    text: page.t("still ← Energie → laut", "quiet ← energy → loud")
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: Kirigami.Units.smallSpacing

                Rectangle {
                    id: frame
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    color: KanteStyle.sunkenColor
                    border.width: KanteStyle.borderWidth
                    border.color: KanteStyle.frameColor

                    // The path between the stones.
                    KanteCanvas {
                        id: route
                        anchors.fill: parent
                        property color ink: KanteStyle.mapRouteColor
                        repaintOn: [page.stones, ink]
                        onWidthChanged: requestPaint()
                        onHeightChanged: requestPaint()

                        onPaint: {
                            var c = getContext("2d")
                            c.clearRect(0, 0, width, height)
                            c.strokeStyle = ink
                            c.lineWidth = KanteStyle.lineWidth * 2
                            c.beginPath()
                            page.stones.forEach(function (s, i) {
                                if (i === 0) {
                                    c.moveTo(page.px(s), page.py(s))
                                    return
                                }
                                c.lineTo(page.px(s), page.py(s))
                            })
                            c.stroke()
                        }
                    }

                    Repeater {
                        model: page.songs
                        delegate: Rectangle {
                            required property var modelData
                            width: KanteStyle.markerSize
                            height: width
                            radius: KanteStyle.themed ? 0 : width / 2
                            x: page.px(modelData) - width / 2
                            y: page.py(modelData) - height / 2
                            color: KanteStyle.focusColor
                            opacity: page.phase === 2 ? KanteStyle.dimOpacity : KanteStyle.doneOpacity
                        }
                    }

                    // The stones, numbered in playing order; the one that sounds is filled.
                    Repeater {
                        model: page.stones
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            readonly property bool playing: index === page.stone
                            width: KanteStyle.markerSize * 3
                            height: width
                            radius: KanteStyle.themed ? 0 : width / 2
                            x: page.px(modelData) - width / 2
                            y: page.py(modelData) - height / 2
                            color: playing ? KanteStyle.accentColor : KanteStyle.backgroundColor
                            border.width: KanteStyle.lineWidth * 2
                            border.color: KanteStyle.accentColor

                            QQC2.Label {
                                anchors.centerIn: parent
                                text: parent.index + 1
                                color: parent.playing ? KanteStyle.accentForegroundColor : KanteStyle.textColor
                                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, true)
                            }
                        }
                    }

                    // Start and target by name, so the ends of the path are clear.
                    Repeater {
                        model: [{ song: page.from, de: "Start", en: "Start" }, { song: page.target, de: "Ziel", en: "Target" }]
                        delegate: KanteSectionLabel {
                            required property var modelData
                            visible: modelData.song !== null
                            x: modelData.song ? Math.min(page.px(modelData.song) + KanteStyle.markerSize * 2, frame.width - width - KanteStyle.markerSize) : 0
                            y: modelData.song ? page.py(modelData.song) - height - KanteStyle.markerSize * 2.5 : 0
                            text: page.t(modelData.de, modelData.en)
                            color: KanteStyle.textColor
                        }
                    }

                    MouseArea {
                        id: touch
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: function (m) { page.choose(page.songAt(m.x, m.y)) }
                        onPositionChanged: function (m) { page.pointed = page.songAt(m.x, m.y) }
                        onExited: page.pointed = null
                    }

                    KanteHoverTip {
                        target: touch
                        text: page.pointed ? page.pointed.title + " · " + page.pointed.artist : ""
                    }
                }

                // Valence axis.
                KanteSectionLabel {
                    Layout.alignment: Qt.AlignHCenter
                    text: page.t("dunkel ← Stimmung → hell", "dark ← mood → bright")
                }
            }
        }

        KanteLegend {
            Layout.fillWidth: true
            model: [
                { color: KanteStyle.focusColor, text: page.t("Stück", "Song") },
                { color: KanteStyle.accentColor, text: page.t("Stein, Nummer = Reihenfolge", "Stone, number = order") },
                { color: KanteStyle.mapRouteColor, marker: "line", text: page.t("Weg", "Path") }
            ]
        }

        QQC2.Label {
            Layout.fillWidth: true
            text: page.stone >= 0 ? page.song.title + " · " + page.song.artist : ""
            visible: page.phase === 2 && page.stone >= 0
            color: KanteStyle.textColor
            elide: Text.ElideRight
            font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
        }

        QQC2.Label {
            Layout.fillWidth: true
            color: KanteStyle.mutedTextColor
            wrapMode: Text.WordWrap
            text: {
                if (page.note !== "") {
                    return page.note
                }
                if (page.phase === 0) {
                    return page.t("Tippe den Anfang: wo bist du gerade?", "Tap the start: where are you now?")
                }
                if (page.phase === 1) {
                    return page.t("Tippe das Ziel: wohin willst du?", "Tap the target: where do you want to go?")
                }
                var n = page.stone >= 0 ? page.t("Stein ", "Stone ") + (page.stone + 1) + page.t(" von ", " of ") + page.stones.length : ""
                return n + (n !== "" ? " · " : "") + page.t("Tippe erneut für einen neuen Weg.", "Tap again for a new path.")
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.songs.length === 0
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: page.app.busy !== "" ? page.t("Lade die Sammlung", "Loading the library")
                : page.t("Keine Landkarte", "No map")
            text: page.app.busy !== "" ? ""
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse sind die Stücke nicht im Klangraum verortet.",
                             "AudioMuse-AI is missing: without analysis the songs have no place in sound space.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
