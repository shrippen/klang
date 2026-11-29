import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Puls: the person taps a tempo (pointer or Space); after three taps the bpm shows, the song
// nearest in tempo plays, and a heart beats at that tempo. Every song sits on a labelled
// tempo ring; the ring around the heart flashes on each beat that is heard.
//
//          60  80  100            the ring runs like a gauge, from lower left
//       .  .  . ' '  .  .  120    over the top to lower right
//      .     (  96  )      .
//       '  .  heart  .  '  160
//
// Screenshot hook (demo build only): --act <bpm> (e.g. --act 124) sets the tempo as if tapped.
ModePage {
    id: page

    title: t("Puls", "Pulse")
    thought: t(
        "Musik hört man nicht nur mit den Ohren. Der Fuß wippt, bevor der Kopf entschieden hat, und beim Laufen passt sich der Schritt an. Hier fragt niemand nach einem Titel: du gibst deinen Takt vor, und die Sammlung fällt in deinen Schritt.",
        "Music is not heard with the ears alone. The foot taps before the head has decided, and when running the stride adapts. Nobody asks for a title here: you give your beat, and the library falls into step.")
    needs: t(
        "Tempo je Stück aus AudioMuse; auf einem Telefon später Schrittfrequenz oder Puls statt Tippen.",
        "Tempo per song from AudioMuse; on a phone later cadence or pulse instead of tapping.")

    readonly property real bpmMin: 50
    readonly property real bpmMax: 180
    readonly property var scaleMarks: [60, 80, 100, 120, 140, 160, 180]
    // The scale runs like a gauge: from lower left over the top to lower right.
    readonly property real arcFrom: Math.PI * 0.75
    readonly property real arcSpan: Math.PI * 1.5
    readonly property int tapsKept: 5
    readonly property int tapsNeeded: 3
    // Gaps outside 220 and 40 bpm are no tapping: a long one starts a new measure.
    readonly property real gapMin: 60 / 220
    readonly property real gapMax: 60 / 40
    readonly property real fadeSeconds: 3
    readonly property int tickMs: 33
    readonly property real kickDecay: 5
    readonly property real heardDecay: 6
    // The dots sit on this many tracks inside the ring, so close tempos do not cover each other.
    readonly property int lanes: 4
    readonly property real hoverReach: Kirigami.Units.gridUnit * 1.2

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []

    property var taps: []
    property real bpm: 0
    property real lastTap: 0
    property real now: Date.now() / 1000
    property real heard: 0
    property var match: null
    property var pointed: null

    // Ring geometry, from the room the page has.
    readonly property real cx: ring.width / 2
    readonly property real cy: ring.height * 0.46
    readonly property real radius: Math.min(ring.width * 0.4, ring.height * 0.38)

    function angle(value) {
        var v = Math.max(bpmMin, Math.min(bpmMax, value))
        return arcFrom + (v - bpmMin) / (bpmMax - bpmMin) * arcSpan
    }

    function dotX(song, i) {
        return cx + Math.cos(angle(song.bpm)) * (radius - KanteStyle.unit(10) - (i % lanes) * KanteStyle.unit(8))
    }

    function dotY(song, i) {
        return cy + Math.sin(angle(song.bpm)) * (radius - KanteStyle.unit(10) - (i % lanes) * KanteStyle.unit(8))
    }

    function tap() {
        var t = Date.now() / 1000
        if (taps.length > 0 && t - taps[taps.length - 1] > gapMax) {
            taps = []
        }
        taps = taps.concat([t]).slice(-tapsKept)
        lastTap = t
        if (taps.length < tapsNeeded) {
            return
        }
        var gap = (taps[taps.length - 1] - taps[0]) / (taps.length - 1)
        if (gap < gapMin) {
            return
        }
        setTempo(Math.round(60 / gap))
    }

    function setTempo(value) {
        bpm = value
        var id = app.byTempo(bpm, "[]")
        if (id === "" || (match && match.id === id)) {
            return
        }
        match = songs.find(function (s) { return s.id === id }) || null
        app.fadeTo(id, fadeSeconds)
    }

    function songAt(x, y) {
        var best = null
        var bestD = hoverReach
        for (var i = 0; i < songs.length; i++) {
            var d = Math.hypot(dotX(songs[i], i) - x, dotY(songs[i], i) - y)
            if (d < bestD) {
                best = songs[i]
                bestD = d
            }
        }
        return best
    }

    function begin() {
        if (act === "" || songs.length === 0 || bpm > 0) {
            return
        }
        lastTap = Date.now() / 1000
        setTempo(Number(act))
    }

    onSongsChanged: begin()
    Component.onCompleted: {
        app.loadCatalog(300)
        begin()
        stage.forceActiveFocus()
    }

    // One beat heard: the outer ring flashes.
    Connections {
        target: page.app
        function onBeatsChanged() { page.heard = 1 }
    }

    Timer {
        interval: page.tickMs
        running: true
        repeat: true
        onTriggered: {
            page.now = Date.now() / 1000
            page.heard = Math.max(0, page.heard - page.tickMs / 1000 * page.heardDecay)
        }
    }

    Item {
        id: stage
        anchors.fill: parent
        visible: page.songs.length > 0
        focus: true
        Keys.onSpacePressed: function (e) {
            if (!e.isAutoRepeat) {
                page.tap()
            }
        }

        // The heart beats on in the tapped tempo, also after the tapping stops.
        readonly property real beatLength: page.bpm > 0 ? 60 / page.bpm : 1
        readonly property real phase: page.bpm > 0 ? ((page.now - page.lastTap) / beatLength) % 1 : 1
        readonly property real kick: page.bpm > 0
            ? Math.exp(-phase * page.kickDecay)
            : Math.exp(-(page.now - page.lastTap) * page.kickDecay * 1.6)

        Item {
            id: ring
            anchors { fill: parent; bottomMargin: Kirigami.Units.gridUnit * 4 }

            // The scale arc, its ticks and the pointer at the tapped tempo.
            KanteCanvas {
                id: scale
                anchors.fill: parent
                property color ink: KanteStyle.mutedTextColor
                property color needle: KanteStyle.accentColor
                repaintOn: [page.bpm]
                onWidthChanged: requestPaint()
                onHeightChanged: requestPaint()

                onPaint: {
                    var c = getContext("2d")
                    c.clearRect(0, 0, width, height)
                    c.strokeStyle = ink
                    c.lineWidth = KanteStyle.lineWidth
                    c.beginPath()
                    c.arc(page.cx, page.cy, page.radius, page.arcFrom, page.arcFrom + page.arcSpan)
                    c.stroke()
                    page.scaleMarks.forEach(function (v) {
                        var a = page.angle(v)
                        c.beginPath()
                        c.moveTo(page.cx + Math.cos(a) * page.radius, page.cy + Math.sin(a) * page.radius)
                        c.lineTo(page.cx + Math.cos(a) * (page.radius + KanteStyle.unit(8)), page.cy + Math.sin(a) * (page.radius + KanteStyle.unit(8)))
                        c.stroke()
                    })
                    if (page.bpm <= 0) {
                        return
                    }
                    var p = page.angle(page.bpm)
                    c.strokeStyle = needle
                    c.lineWidth = KanteStyle.lineWidth * 3
                    c.beginPath()
                    c.moveTo(page.cx + Math.cos(p) * page.radius * 0.44, page.cy + Math.sin(p) * page.radius * 0.44)
                    c.lineTo(page.cx + Math.cos(p) * (page.radius + KanteStyle.unit(6)), page.cy + Math.sin(p) * (page.radius + KanteStyle.unit(6)))
                    c.stroke()
                }
            }

            Repeater {
                model: page.scaleMarks
                delegate: QQC2.Label {
                    required property int modelData
                    x: page.cx + Math.cos(page.angle(modelData)) * (page.radius + KanteStyle.unit(24)) - width / 2
                    y: page.cy + Math.sin(page.angle(modelData)) * (page.radius + KanteStyle.unit(24)) - height / 2
                    text: modelData
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                }
            }

            KanteSectionLabel {
                x: page.cx - width / 2
                y: page.cy + page.radius * 0.88
                text: page.t("Schläge pro Minute", "Beats per minute")
            }

            // Every song at its tempo.
            Repeater {
                model: page.songs
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool chosen: page.match !== null && page.match.id === modelData.id
                    width: chosen ? KanteStyle.markerSize * 2 : KanteStyle.markerSize
                    height: width
                    radius: KanteStyle.themed ? 0 : width / 2
                    x: page.dotX(modelData, index) - width / 2
                    y: page.dotY(modelData, index) - height / 2
                    color: chosen ? KanteStyle.accentColor : KanteStyle.focusColor
                    border.width: chosen ? KanteStyle.lineWidth : 0
                    border.color: KanteStyle.textColor
                    opacity: chosen ? 1 : KanteStyle.doneOpacity
                }
            }

            // A beat heard in the music: a ring that flashes around the heart.
            Rectangle {
                anchors.centerIn: heart
                width: heart.width + page.radius * 0.5 * (1 - page.heard)
                height: width
                radius: KanteStyle.themed ? 0 : width / 2
                color: "transparent"
                border.width: KanteStyle.lineWidth * 2
                border.color: KanteStyle.tagColor
                opacity: page.heard
            }

            Rectangle {
                id: heart
                x: page.cx - width / 2
                y: page.cy - height / 2
                width: page.radius * (0.6 + stage.kick * 0.18)
                height: width
                radius: KanteStyle.themed ? 0 : width / 2
                color: KanteStyle.accentColor

                QQC2.Label {
                    anchors.centerIn: parent
                    text: page.bpm > 0 ? page.bpm : "···"
                    color: KanteStyle.accentForegroundColor
                    font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize * 2.4, true)
                }
            }
        }

        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onPressed: {
                stage.forceActiveFocus()
                page.tap()
            }
            onPositionChanged: function (m) { page.pointed = page.songAt(m.x, m.y) }
            onExited: page.pointed = null
        }

        KanteHoverTip {
            target: touch
            text: page.pointed ? page.pointed.title + " · " + page.pointed.artist + " · " + page.pointed.bpm + " bpm" : ""
        }

        KanteLegend {
            anchors { left: parent.left; top: parent.top; margins: Kirigami.Units.largeSpacing }
            width: Math.min(implicitWidth, stage.width * 0.28)
            model: [
                { color: KanteStyle.focusColor, text: page.t("Stück bei seinem Tempo", "Song at its tempo") },
                { color: KanteStyle.accentColor, text: page.t("dein Takt, das gewählte Stück", "your beat, the chosen song") },
                { color: KanteStyle.tagColor, marker: "ring", text: page.t("Ring: Schlag gehört", "Ring: beat heard") }
            ]
        }

        ColumnLayout {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Kirigami.Units.largeSpacing }
            spacing: Kirigami.Units.smallSpacing / 2

            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: page.match ? page.match.title : page.t("Tippe deinen Takt", "Tap your beat")
                color: KanteStyle.textColor
                elide: Text.ElideRight
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.6)
            }
            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: page.match
                    ? page.match.artist + " · " + page.match.bpm + " bpm, " + page.t("du", "you") + ": " + page.bpm
                    : page.t("mit dem Finger, der Maus oder der Leertaste; drei Schläge genügen",
                             "with a finger, the mouse or the space bar; three beats are enough")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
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
                : page.t("Kein Takt zu finden", "No beat to find")
            text: page.app.busy !== "" ? ""
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang kein Tempo.",
                             "AudioMuse-AI is missing: without analysis klang knows no tempo.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
