import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Tusche: a brush stroke on rice paper, left to right. Height is energy (high = loud), the
// width of the stroke is mood, taken from how fast the brush moves (fast = thin = bright,
// slow = thick = dark). On release the stroke is sampled in a few places; each takes the
// catalog song nearest its mood. "Linie abspielen" plays them in order, and a glowing
// brush head follows the stroke as the songs change:
//
//   laut   ┌──────────────────────────────┐
//          │      ●2━━━●3                 │   ● a sample, numbered like the songs
//          │ ●1━━━            ━━●4━━●5━●6 │   thick = dark, thin = bright
//   leise  └──────────────────────────────┘
//
// The player has no curve as a task, so the stroke is six songs in a list with a
// crossfade; the head moves between two samples by the song's own progress.
//
// Screenshot hook (demo build only): --act line draws a stroke; --act play also plays it.
ModePage {
    id: page
    byPointer: true

    title: t("Tusche", "Ink")
    thought: t(
        "Stimmung lässt sich schwer in Schieberegler fassen, aber leicht in einen Strich: Wie hoch, wie schnell, wie schwer die Hand ist. Du malst, wie der Abend klingen soll, und die Musik folgt dem Pinsel.",
        "Mood is hard to put into sliders but easy to put into a stroke: how high, how fast, how heavy the hand. You paint how the evening should sound, and the music follows the brush.")
    needs: t(
        "Energie und Stimmung je Stück aus AudioMuse-AI. Eine Kurve als Auftrag an den Player fehlt noch: die Linie wird zu sechs einzeln gewählten Liedern. Druckstärke gibt es nur mit Stift, hier ersetzt durch die Zeichengeschwindigkeit.",
        "Energy and mood per song from AudioMuse-AI. The player has no curve as a task yet: the line becomes six songs chosen one by one. Pressure exists only with a pen, so the drawing speed stands in for it.")

    // The paper and the ink; the mode leaves Kante's colours (agent.md).
    readonly property color paperColor: "#e9e4da"
    readonly property color inkColor: "#1b1915"
    readonly property color softInkColor: "#6b645a"
    readonly property color sealColor: "#c8372d"

    readonly property int catalogSize: 300
    readonly property int sampleCount: 6
    // A stroke with fewer points than this is a tap, not a line.
    readonly property int minPoints: 8
    readonly property real fadeSeconds: 4
    // The brush: width in Kante units, narrowed by speed (px per ms); how much of the
    // last width stays (the hand is heavy).
    readonly property real thinUnits: 2
    readonly property real thickUnits: 18
    readonly property real startUnits: 9
    readonly property real narrowUnits: 7
    readonly property real brushMemory: 0.6
    readonly property real haloRatio: 1.6
    readonly property real haloAlpha: 0.08
    readonly property real inkAlpha: 1
    readonly property int guideCount: 4
    readonly property real guideAlpha: 0.1
    readonly property real sealUnits: 16
    readonly property real headUnits: 34
    readonly property int headGlideMs: 150

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app && load.phase === "ok" ? JSON.parse(app.catalog) : []
    readonly property string songId: song ? song.id : ""

    // The stroke: {x, y (0..1 of the paper), w (px), v (mood 0..1)}. `seals` are its samples:
    // {at (index into the stroke), song}.
    property var brush: []
    property var seals: []
    property string note: ""
    property double lastMs: 0

    readonly property int sealNow: seals.findIndex(function (s) { return s.song.id === songId })
    readonly property real fraction: status.length > 0 ? Math.max(0, Math.min(1, status.position / status.length)) : 0
    // Where the head glows: along the stroke from the song's seal toward the next, by progress.
    readonly property var headAt: {
        if (sealNow < 0 || brush.length === 0) {
            return null
        }
        var from = seals[sealNow].at
        var to = sealNow + 1 < seals.length ? seals[sealNow + 1].at : from
        var pos = from + (to - from) * fraction
        var i = Math.floor(pos)
        var j = Math.min(i + 1, brush.length - 1)
        var f = pos - i
        return Qt.point(brush[i].x + (brush[j].x - brush[i].x) * f, brush[i].y + (brush[j].y - brush[i].y) * f)
    }

    function clamp(v) { return Math.max(0, Math.min(1, v)) }

    function byId(id) {
        return songs.find(function (s) { return s.id === id })
    }

    // One point of the stroke: the brush narrows with speed, and the hand is heavy.
    function addPoint(x, y) {
        var now = Date.now()
        var thin = KanteStyle.unit(thinUnits)
        var thick = KanteStyle.unit(thickUnits)
        var p = { x: clamp(x / paper.width), y: clamp(y / paper.height), w: KanteStyle.unit(startUnits), v: 0 }
        var last = brush.length > 0 ? brush[brush.length - 1] : null
        if (last) {
            var speed = Math.hypot((p.x - last.x) * paper.width, (p.y - last.y) * paper.height) / Math.max(1, now - lastMs)
            var goal = Math.max(thin, Math.min(thick, thick - speed * KanteStyle.unit(narrowUnits)))
            p.w = last.w * brushMemory + goal * (1 - brushMemory)
            if (brush.length === 1) {
                last.w = p.w
                last.v = 1 - (p.w - thin) / (thick - thin)
            }
        }
        p.v = 1 - (p.w - thin) / (thick - thin)
        // A new array, so bindings on the stroke see it grow.
        brush = brush.concat([p])
        lastMs = now
        ink.requestPaint()
    }

    // The seals go first: they read the stroke.
    function wipe() {
        seals = []
        brush = []
        note = ""
        ink.requestPaint()
    }

    // The stroke in `sampleCount` places; each takes the song nearest the mood around it.
    function sample() {
        if (brush.length < minPoints) {
            note = t("Der Strich ist zu kurz. Zieh den Pinsel über das Blatt.", "The stroke is too short. Drag the brush across the sheet.")
            brush = []
            ink.requestPaint()
            return
        }
        var used = []
        var found = []
        var reach = Math.max(1, Math.floor(brush.length / (sampleCount - 1) / 2))
        for (var k = 0; k < sampleCount; k++) {
            var at = Math.round(k / (sampleCount - 1) * (brush.length - 1))
            var near = brush.slice(Math.max(0, at - reach), at + reach + 1)
            var energy = 1 - near.reduce(function (a, p) { return a + p.y }, 0) / near.length
            var mood = near.reduce(function (a, p) { return a + p.v }, 0) / near.length
            var pick = byId(app.nearest(mood, energy, JSON.stringify(used)))
            if (!pick) {
                continue
            }
            used.push(pick.id)
            found.push({ at: at, song: pick })
        }
        seals = found
        note = found.length === 0 ? t("Keine Stücke gefunden.", "No songs found.") : ""
    }

    function playLine() {
        if (seals.length === 0) {
            return
        }
        app.playList(JSON.stringify(seals.map(function (s) { return s.song.id })), fadeSeconds, "next")
    }

    // Screenshot hook: a stroke like the sketch's, as if drawn.
    function demo() {
        if (act === "" || songs.length === 0 || brush.length > 0 || paper.width === 0) {
            return
        }
        var n = 60
        var line = []
        for (var i = 0; i < n; i++) {
            var f = i / (n - 1)
            line.push({
                x: 0.05 + f * 0.9,
                y: 0.45 - 0.3 * Math.sin(f * 5) * Math.sin(f * 2.2 + 0.4),
                w: KanteStyle.unit(thinUnits + (thickUnits - thinUnits) * 0.5 * (1 + Math.sin(f * 4))),
                v: 0.5 * (1 - Math.sin(f * 4))
            })
        }
        brush = line
        ink.requestPaint()
        sample()
        if (act === "play") {
            playLine()
        }
    }

    onSongsChanged: demo()
    Component.onCompleted: {
        load.request = app.loadCatalog(catalogSize)
        paper.forceActiveFocus()
        demo()
    }

    Keys.onReturnPressed: playLine()
    Keys.onSpacePressed: playLine()
    Keys.onDeletePressed: wipe()
    Keys.onEscapePressed: wipe()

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
                Caption {
                    id: yAxis
                    anchors.centerIn: parent
                    rotation: -90
                    text: page.t("leise ← Energie → laut", "quiet ← energy → loud")
                }
            }

            // The sheet.
            Rectangle {
                id: paper
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: page.paperColor
                border.width: KanteStyle.lineWidth
                border.color: page.softInkColor
                clip: true
                activeFocusOnTab: true
                Accessible.role: Accessible.Pane
                Accessible.name: page.t("Reispapier; mit der Maus oder dem Finger eine Linie ziehen, Eingabe spielt sie, Entf macht ein neues Blatt",
                                        "Rice paper; drag a line with the mouse or finger, Enter plays it, Delete starts a new sheet")
                onWidthChanged: {
                    ink.requestPaint()
                    page.demo()
                }
                onHeightChanged: ink.requestPaint()

                Canvas {
                    id: ink
                    anchors.fill: parent
                    onPaint: {
                        var ctx = getContext("2d")
                        ctx.clearRect(0, 0, width, height)

                        // Faint rules mark the energy levels.
                        ctx.strokeStyle = page.inkColor
                        ctx.lineWidth = 1
                        ctx.globalAlpha = page.guideAlpha
                        for (var g = 1; g < page.guideCount; g++) {
                            ctx.beginPath()
                            ctx.moveTo(0, height * g / page.guideCount)
                            ctx.lineTo(width, height * g / page.guideCount)
                            ctx.stroke()
                        }

                        // The stroke twice: a wet halo, then the ink itself.
                        ctx.lineCap = "round"
                        ctx.lineJoin = "round"
                        var pass = [[page.haloRatio, page.haloAlpha], [1, page.inkAlpha]]
                        for (var r = 0; r < pass.length; r++) {
                            ctx.globalAlpha = pass[r][1]
                            for (var i = 1; i < page.brush.length; i++) {
                                var a = page.brush[i - 1]
                                var b = page.brush[i]
                                ctx.lineWidth = b.w * pass[r][0]
                                ctx.beginPath()
                                ctx.moveTo(a.x * width, a.y * height)
                                ctx.lineTo(b.x * width, b.y * height)
                                ctx.stroke()
                            }
                        }
                    }
                }

                Caption {
                    anchors { left: parent.left; top: parent.top; margins: Kirigami.Units.smallSpacing }
                    text: page.t("laut", "loud")
                    opacity: 0.6
                }
                Caption {
                    anchors { left: parent.left; bottom: parent.bottom; margins: Kirigami.Units.smallSpacing }
                    text: page.t("leise", "quiet")
                    opacity: 0.6
                }
                Caption {
                    anchors.centerIn: parent
                    visible: page.brush.length === 0
                    text: page.t("zeichne von links nach rechts", "draw from left to right")
                    opacity: 0.5
                }

                // A seal on the stroke for each song, numbered in playing order.
                Repeater {
                    model: page.seals
                    delegate: Rectangle {
                        id: seal
                        required property var modelData
                        required property int index
                        readonly property var at: page.brush[modelData.at]
                        readonly property bool now: index === page.sealNow
                        x: at.x * paper.width - width / 2
                        y: at.y * paper.height - height / 2
                        width: KanteStyle.unit(page.sealUnits)
                        height: width
                        color: now ? page.sealColor : page.paperColor
                        border.width: KanteStyle.lineWidth * 2
                        border.color: page.sealColor
                        Text {
                            anchors.centerIn: parent
                            text: seal.index + 1
                            color: seal.now ? page.paperColor : page.sealColor
                            font: KanteStyle.labelFont()
                        }
                    }
                }

                // The brush head: a glow that follows the line with the music.
                Canvas {
                    id: head
                    readonly property real glow: page.app ? Math.min(1, page.app.level) : 0
                    visible: page.headAt !== null
                    width: KanteStyle.unit(page.headUnits)
                    height: width
                    x: (page.headAt ? page.headAt.x * paper.width : 0) - width / 2
                    y: (page.headAt ? page.headAt.y * paper.height : 0) - height / 2
                    scale: 1 + glow * 0.7
                    opacity: 0.6 + glow * 0.4
                    Behavior on x { NumberAnimation { duration: page.headGlideMs } }
                    Behavior on y { NumberAnimation { duration: page.headGlideMs } }
                    onPaint: {
                        var ctx = getContext("2d")
                        ctx.clearRect(0, 0, width, height)
                        var g = ctx.createRadialGradient(width / 2, height / 2, 0, width / 2, height / 2, width / 2)
                        g.addColorStop(0, "#ffd28a")
                        g.addColorStop(0.35, Qt.rgba(0.95, 0.38, 0.2, 0.7))
                        g.addColorStop(1, Qt.rgba(0.95, 0.38, 0.2, 0))
                        ctx.fillStyle = g
                        ctx.beginPath()
                        ctx.arc(width / 2, height / 2, width / 2, 0, 2 * Math.PI)
                        ctx.fill()
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.CrossCursor
                    // The press is held back: a click without a drag keeps the old stroke.
                    property var downAt: null

                    onPressed: function (m) {
                        paper.forceActiveFocus()
                        downAt = Qt.point(m.x, m.y)
                    }
                    onPositionChanged: function (m) {
                        if (!pressed) {
                            return
                        }
                        if (downAt) {
                            page.wipe()
                            page.addPoint(downAt.x, downAt.y)
                            downAt = null
                        }
                        page.addPoint(m.x, m.y)
                    }
                    onReleased: {
                        if (downAt) {
                            downAt = null
                            return
                        }
                        page.sample()
                    }
                }
            }
        }

        // The key to the stroke: what its height and width mean.
        Flow {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            Caption { text: page.t("Höhe = Energie", "Height = energy") }
            Key {
                thickness: KanteStyle.unit(page.thinUnits)
                label: page.t("Breite: dünn, schnell = heiter", "Width: thin, fast = bright")
            }
            Key {
                thickness: KanteStyle.unit(page.thickUnits)
                label: page.t("dick, langsam = düster", "thick, slow = dark")
            }
        }

        // The songs of the stroke in order; the one playing is filled.
        Flow {
            id: chips
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Repeater {
                model: page.seals
                delegate: Rectangle {
                    id: chip
                    required property var modelData
                    required property int index
                    readonly property bool now: index === page.sealNow
                    implicitWidth: Math.min(label.implicitWidth + Kirigami.Units.largeSpacing * 2, chips.width)
                    implicitHeight: label.implicitHeight + Kirigami.Units.smallSpacing * 2
                    color: now ? page.inkColor : "transparent"
                    border.width: KanteStyle.lineWidth
                    border.color: page.inkColor
                    Accessible.name: (index + 1) + ". " + modelData.song.title + (now ? page.t(", läuft", ", playing") : "")
                    QQC2.Label {
                        id: label
                        anchors.centerIn: parent
                        width: Math.min(implicitWidth, chip.width - Kirigami.Units.largeSpacing * 2)
                        elide: Text.ElideRight
                        text: (chip.index + 1) + "  " + chip.modelData.song.title + " · " + chip.modelData.song.artist
                        color: chip.now ? page.paperColor : page.inkColor
                        font.bold: chip.now
                    }
                }
            }
        }

        QQC2.Label {
            Layout.fillWidth: true
            visible: text !== ""
            color: page.inkColor
            wrapMode: Text.WordWrap
            text: page.note !== "" ? page.note
                : page.seals.length === 0 ? page.t("Zeichne eine Linie: oben laut, unten leise; schnell gezogen ist sie dünn und heiter, langsam dick und düster.",
                                                    "Draw a line: loud above, quiet below; drawn fast it is thin and bright, slow it is thick and dark.")
                : ""
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            KanteButton {
                text: page.t("Linie abspielen", "Play the line")
                enabled: page.seals.length > 0
                onClicked: { page.playLine(); paper.forceActiveFocus() }
            }
            KanteButton {
                text: page.t("Neues Blatt", "New sheet")
                enabled: page.brush.length > 0
                onClicked: { page.wipe(); paper.forceActiveFocus() }
            }
        }
    }

    LoadState {
        id: load
        app: page.app
        z: 1
        needsMuse: true
        blank: page.songs.length === 0
        loadingTitle: page.t("Lade die Sammlung", "Loading the library")
        emptyTitle: page.t("Kein Papier", "No paper")
        emptyText: page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        museText: page.t("AudioMuse-AI fehlt: ohne Analyse gibt es keine Energie und Stimmung, die der Strich treffen könnte.",
                         "AudioMuse-AI is missing: without analysis there is no energy and mood for the stroke to hit.")
    }

    // A small mono caption in ink.
    component Caption: QQC2.Label {
        color: page.inkColor
        font.family: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize).family
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 1.5
    }

    // One entry of the key: a bar as thick as the stroke it stands for, and what it means.
    component Key: Row {
        id: key
        property real thickness
        property string label
        spacing: Kirigami.Units.smallSpacing

        Rectangle {
            width: KanteStyle.unit(24)
            height: key.thickness
            radius: height / 2
            anchors.verticalCenter: parent.verticalCenter
            color: page.inkColor
        }
        QQC2.Label {
            text: key.label
            color: page.inkColor
            font: Kirigami.Theme.smallFont
        }
    }
}
