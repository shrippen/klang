import QtQuick
import QtCore
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Webstuhl: six songs are threads, time runs left to right in 12 columns. A set cell is a
// stretch of time in which its thread sounds; the pattern is the score.
//
//            1   2   3   4   5   6  ...  12      <- time, a column is `columnS` seconds
//   thread 1 ▓▓  ▓▓  ░░  ░░  ░░  ▓▓       the seed song
//   thread 2 ░░  ▓▓  ▓▓  ▓▓  ░░  ░░       its five neighbours by valence,
//   ...                 ▲ head              energy and tempo
//
// "Weben" moves the head over the columns; each thread glides up where its cell is set and
// down where not. All six parts stay in the scene, so a thread keeps running (looping)
// while silent. Keys: arrows move the cursor, space sets a cell, Enter weaves or stops.
//
// Screenshot hook (demo build only, window.arg): --act weave  weaves, head on column 5.
ModePage {
    id: page

    title: t("Webstuhl", "Loom")
    thought: t(
        "Sechs Lieder sind Fäden, die Zeit läuft von links nach rechts. Du webst ein Muster aus Feldern; jedes Feld ist ein Stück Zeit, in dem der Faden singt. Das Gewebe ist die Partitur, und der Kamm geht darüber.",
        "Six songs are threads, time runs left to right. You weave a pattern of cells; each cell is a stretch of time in which the thread sings. The weave is the score, and the head moves over it.")
    needs: t(
        "AudioMuse-AI für die Nachbarn nach Stimmung, Energie und Tempo; mehrere Quellen, deren Pegel gleiten. Die Szene ist kein zeitlicher Plan im Voraus (Beginn und Ende je Quelle): die Oberfläche schickt jede Änderung zur rechten Zeit. Die Fäden laufen im Kreis weiter, auch wenn sie still sind.",
        "AudioMuse-AI for the neighbours by mood, energy and tempo; several sources whose levels glide. The scene is not a plan in time ahead (begin and end per source): the page sends each change on time. The threads keep looping while silent.")

    readonly property int threads: 6
    readonly property int columns: 12
    // A column lasts this long.
    readonly property int columnS: 4
    readonly property int catalogSize: 400
    // A tempo difference of one octave counts like a mood difference of this size.
    readonly property real tempoWeight: 1
    readonly property real threadGain: 0.8
    readonly property real glideS: 0.6
    // The scene is sent this often as well, so a late-starting thread joins in.
    readonly property int sceneMs: 500
    // Chance of a set cell in a random pattern.
    readonly property real randomShare: 0.4
    // Geometry, in Kante units.
    readonly property real nameUnits: 120
    readonly property real marginUnits: 16
    readonly property real cellMaxUnits: 60
    readonly property real headUnits: 36
    // Warp threads drawn over a set cell.
    readonly property int warps: 3

    readonly property string act: window ? window.arg("--act", "") : ""

    property var lineup: []
    property bool started: false
    property bool weaving: false
    property int head: -1
    property int cursorRow: 0
    property int cursorCol: 0
    // pattern[row][col]: is the cell set.
    property var pattern: defaultPattern()

    readonly property var songs: app ? JSON.parse(app.catalog) : []

    function defaultPattern() {
        var rows = []
        for (var r = 0; r < threads; r++) {
            var row = []
            for (var c = 0; c < columns; c++) {
                row.push((c + r * 3) % 7 < 3)
            }
            rows.push(row)
        }
        return rows
    }

    function hueOf(id) {
        var h = 0
        for (var i = 0; i < id.length; i++) {
            h = (h * 31 + id.charCodeAt(i)) % 360
        }
        return h / 360
    }

    // Octaves apart, half and double time counting as the same tempo: 0..0.5.
    function tempoGap(a, b) {
        if (typeof a !== "number" || typeof b !== "number" || a <= 0 || b <= 0) {
            return 0
        }
        var octaves = Math.log(a / b) / Math.LN2
        return Math.abs(octaves - Math.round(octaves))
    }

    // The song playing now (else the first one in the catalog) and its nearest by valence,
    // energy and tempo; the seed itself is nearest and so thread one.
    function pick(list) {
        var seed = list[0]
        var playing = page.song ? page.song.id : ""
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === playing) {
                seed = list[i]
            }
        }
        var order = list.map(function (s) {
            var d = Math.hypot(s.valence - seed.valence, s.energy - seed.energy, tempoWeight * tempoGap(s.bpm, seed.bpm))
            return { s: s, d: d }
        })
        order.sort(function (a, b) { return a.d - b.d })
        return order.slice(0, threads).map(function (o) {
            return { id: o.s.id, title: o.s.title, artist: o.s.artist, bpm: o.s.bpm, hue: hueOf(o.s.id) }
        })
    }

    function begin() {
        if (started) {
            return
        }
        var list = songs.filter(function (s) {
            return typeof s.energy === "number" && typeof s.valence === "number"
        })
        if (list.length < threads) {
            return
        }
        lineup = pick(list)
        started = true
        if (act === "weave") {
            weave()
            head = 4
            send()
        }
    }

    // Every thread, at its level for the head's column. Not weaving, nothing is sent:
    // a scene of silent parts would start six streams that cannot be heard.
    function send() {
        if (!started || !weaving) {
            return
        }
        var parts = lineup.map(function (s, r) {
            var on = pattern[r][head]
            return { id: s.id, gain: on ? threadGain : 0 }
        })
        app.scene(JSON.stringify(parts), glideS)
    }

    function weave() {
        if (!started) {
            return
        }
        weaving = true
        head = 0
        columnTimer.restart()
        send()
    }

    function halt() {
        weaving = false
        head = -1
        columnTimer.stop()
        app.stop()
    }

    function toggleWeave() {
        if (weaving) {
            halt()
            return
        }
        weave()
    }

    function advance() {
        head = (head + 1) % columns
        send()
    }

    function save() {
        keep.cells = pattern.map(function (row) {
            return row.map(function (on) { return on ? "1" : "0" }).join("")
        }).join("")
    }

    function restore() {
        if (keep.cells.length !== threads * columns) {
            return
        }
        var rows = []
        for (var r = 0; r < threads; r++) {
            var row = []
            for (var c = 0; c < columns; c++) {
                row.push(keep.cells.charAt(r * columns + c) === "1")
            }
            rows.push(row)
        }
        pattern = rows
    }

    function setPattern(rows) {
        pattern = rows
        save()
        send()
    }

    function flip(r, c) {
        setPattern(pattern.map(function (row, i) {
            return i !== r ? row : row.map(function (on, j) { return j === c ? !on : on })
        }))
    }

    function shuffle() {
        setPattern(pattern.map(function (row) {
            return row.map(function () { return Math.random() < randomShare })
        }))
    }

    function clear() {
        setPattern(pattern.map(function (row) {
            return row.map(function () { return false })
        }))
    }

    function step(dRow, dCol) {
        cursorRow = Math.max(0, Math.min(threads - 1, cursorRow + dRow))
        cursorCol = Math.max(0, Math.min(columns - 1, cursorCol + dCol))
    }

    function clock(col) {
        var s = col * columnS
        return Math.floor(s / 60) + ":" + (s % 60 < 10 ? "0" : "") + (s % 60)
    }

    readonly property string statusLine: weaving
        ? t("Spalte " + (head + 1) + " von " + columns + " · " + clock(head),
            "Column " + (head + 1) + " of " + columns + " · " + clock(head))
        : t("Tippe Felder. Jede Spalte dauert " + columnS + " s.", "Tap cells. Every column lasts " + columnS + " s.")

    Settings {
        id: keep
        category: "webstuhl"
        property string cells: ""
    }

    Connections {
        target: page.app
        function onCatalogChanged() { page.begin() }
    }

    Component.onCompleted: {
        restore()
        app.loadCatalog(catalogSize)
        begin()
        stage.forceActiveFocus()
    }

    Keys.onLeftPressed: step(0, -1)
    Keys.onRightPressed: step(0, 1)
    Keys.onUpPressed: step(-1, 0)
    Keys.onDownPressed: step(1, 0)
    Keys.onSpacePressed: flip(cursorRow, cursorCol)
    Keys.onReturnPressed: toggleWeave()
    Keys.onEnterPressed: toggleWeave()

    Timer {
        id: columnTimer
        interval: page.columnS * 1000
        repeat: true
        running: page.weaving && !page.paused
        onTriggered: page.advance()
    }

    Timer {
        interval: page.sceneMs
        running: page.weaving && !page.paused
        repeat: true
        onTriggered: page.send()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.lineup.length > 0

        // The loom.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Webstuhl; Pfeiltasten bewegen den Cursor, Leertaste setzt ein Feld, Enter webt oder hält an",
                                    "Loom; arrow keys move the cursor, space sets a cell, Enter weaves or stops")

            readonly property real pad: KanteStyle.unit(page.marginUnits)
            readonly property real nameW: KanteStyle.unit(page.nameUnits)
            readonly property real headH: KanteStyle.unit(page.headUnits)
            readonly property real cellW: Math.max(KanteStyle.unit(12), (width - pad * 2 - nameW) / page.columns)
            readonly property real cellH: Math.max(KanteStyle.unit(16), Math.min(KanteStyle.unit(page.cellMaxUnits), (height - pad * 2 - headH) / page.threads))
            readonly property real gridX: pad + nameW
            readonly property real gridY: (height - headH - cellH * page.threads) / 2 + headH
            // An empty cell: the stage lifted a little towards its text.
            readonly property color empty: Qt.tint(KanteStyle.stageColor, Qt.alpha(KanteStyle.stageTextColor, 0.14))

            // The axis: each column's number and time, the head's lit.
            Text {
                x: stage.pad
                y: stage.gridY - stage.headH + KanteStyle.unit(2)
                width: stage.nameW - KanteStyle.unit(8)
                text: page.t("Zeit →", "Time →")
                color: KanteStyle.mutedTextColor
                font: KanteStyle.labelFont()
            }
            Repeater {
                model: page.columns
                delegate: Column {
                    id: tick
                    required property int index
                    readonly property bool now: index === page.head
                    x: stage.gridX + index * stage.cellW
                    y: stage.gridY - stage.headH + KanteStyle.unit(2)
                    width: stage.cellW
                    spacing: KanteStyle.unit(2)
                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: tick.index + 1
                        color: tick.now ? KanteStyle.stageTextColor : KanteStyle.mutedTextColor
                        font: KanteStyle.labelFont()
                    }
                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: page.clock(tick.index)
                        visible: stage.cellW > KanteStyle.unit(34)
                        color: KanteStyle.mutedTextColor
                        font: KanteStyle.labelFont()
                    }
                    Rectangle {
                        width: parent.width - KanteStyle.unit(2)
                        height: KanteStyle.unit(4)
                        color: tick.now ? KanteStyle.stageTextColor : stage.empty
                    }
                }
            }

            // The thread names, in their colours.
            Repeater {
                model: page.lineup
                delegate: Item {
                    id: label
                    required property int index
                    required property var modelData
                    x: stage.pad
                    y: stage.gridY + index * stage.cellH
                    width: stage.nameW - KanteStyle.unit(8)
                    height: stage.cellH

                    Text {
                        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
                        text: (label.index === 0 ? "★ " : "") + label.modelData.title
                        color: Qt.hsla(label.modelData.hue, 0.55, 0.65, 1)
                        font: KanteStyle.labelFont()
                        elide: Text.ElideRight
                    }
                    MouseArea {
                        id: nameHover
                        anchors.fill: parent
                        hoverEnabled: true
                    }
                    KanteHoverTip {
                        target: nameHover
                        text: label.modelData.title + " · " + label.modelData.artist
                            + (typeof label.modelData.bpm === "number" ? " · " + Math.round(label.modelData.bpm) + " bpm" : "")
                    }
                }
            }

            // The cells, row after row; none while there are no threads.
            Repeater {
                model: page.lineup.length > 0 ? page.threads * page.columns : 0
                delegate: Item {
                    id: cell
                    required property int index
                    readonly property int row: Math.floor(index / page.columns)
                    readonly property int col: index % page.columns
                    readonly property bool on: page.pattern[row][col]
                    readonly property color tint: Qt.hsla(page.lineup[row].hue, 0.6, 0.5, 1)
                    readonly property bool cursor: stage.activeFocus && row === page.cursorRow && col === page.cursorCol

                    x: stage.gridX + col * stage.cellW
                    y: stage.gridY + row * stage.cellH
                    width: stage.cellW
                    height: stage.cellH

                    Rectangle {
                        anchors { fill: parent; margins: 1 }
                        color: cell.on ? cell.tint : stage.empty
                        border.width: cell.cursor ? KanteStyle.unit(2) : 0
                        border.color: KanteStyle.stageTextColor

                        // The weave: warp threads over the set cell.
                        Row {
                            anchors.fill: parent
                            visible: cell.on
                            spacing: width / (page.warps * 2)
                            leftPadding: spacing / 2
                            Repeater {
                                model: page.warps
                                delegate: Rectangle {
                                    width: parent.spacing
                                    height: parent.height
                                    color: Qt.rgba(1, 1, 1, 0.22)
                                }
                            }
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            page.cursorRow = cell.row
                            page.cursorCol = cell.col
                            page.flip(cell.row, cell.col)
                            stage.forceActiveFocus()
                        }
                        Accessible.role: Accessible.CheckBox
                        Accessible.checked: cell.on
                        Accessible.name: page.lineup[cell.row].title + ", " + page.t("Spalte ", "column ") + (cell.col + 1)
                    }
                }
            }

            // The head's column, drawn over the cells.
            Rectangle {
                z: 1
                visible: page.head >= 0
                x: stage.gridX + page.head * stage.cellW
                y: stage.gridY
                width: stage.cellW
                height: stage.cellH * page.threads
                color: Qt.alpha(KanteStyle.stageTextColor, 0.28)
            }
        }

        // Controls, the state, the key to the picture.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                KanteButton {
                    text: page.weaving ? page.t("Anhalten", "Stop") : page.t("Weben", "Weave")
                    onClicked: { page.toggleWeave(); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.t("Zufallsmuster", "Random pattern")
                    onClicked: { page.shuffle(); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.t("Leeren", "Clear")
                    onClicked: { page.clear(); stage.forceActiveFocus() }
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.statusLine
                    color: KanteStyle.mutedTextColor
                    elide: Text.ElideRight
                }
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: Qt.hsla(page.lineup.length > 0 ? page.lineup[0].hue : 0, 0.6, 0.5, 1), text: page.t("gewebtes Feld: der Faden singt in dieser Spalte", "woven cell: the thread sings in this column") },
                    { color: stage.empty, text: page.t("leeres Feld: der Faden schweigt", "empty cell: the thread is silent") },
                    { color: KanteStyle.stageTextColor, text: page.t("helle Spalte: der Kamm, hier wird gerade gespielt", "lit column: the head, playing now") },
                    { color: KanteStyle.mutedTextColor, text: page.t("Zeile: ein Lied, ★ ist das Ausgangslied, die Farbe bleibt", "row: a song, ★ is the seed, its colour stays") }
                ]
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
        visible: page.lineup.length === 0
        spacing: KanteStyle.unit(12)

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
            visible: running
        }
        KanteEmptyState {
            Layout.fillWidth: true
            visible: page.app.busy === ""
            title: page.app.failed !== "" ? page.t("Laden fehlgeschlagen", "Loading failed") : page.t("Nichts zu weben", "Nothing to weave")
            text: !page.app.muse
                ? page.t("AudioMuse-AI fehlt: ohne Analyse findet klang keine verwandten Fäden.",
                         "AudioMuse-AI is missing: without analysis klang finds no related threads.")
                : page.app.failed !== "" ? page.app.trouble
                : page.t("Zu wenige analysierte Lieder in der Sammlung.", "Too few analysed songs in the library.")
        }
    }
}
