import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Atemzug: hold the circle (pointer or Space) to breathe in, let go to breathe out. One calm
// song sounds through the breath: in opens it (louder, the low-pass climbs towards 9 kHz),
// out closes it (quiet and dull, about 250 Hz).
//
//        . ' - . dashed: the guide, one breath in 11 s, to breathe along
//      (   ( o )   )   rings: your lung, swelling while you hold
//        ' - . '       word inside: gedrückt halten (two lines) / einatmen / ausatmen
//
// The song is the one carried into the mode; without one the calmest of the catalog (AudioMuse
// energy), without AudioMuse the song that plays, else one from the shelf. The breath is sent
// as a scene (app.scene) with one part and its strip, glided. The player has no playback speed
// per song: the breath's tempo is only shown, the song keeps its own.
//
// Screenshot hook (demo build only): --act in | out shows the breath held or let go.
ModePage {
    id: page

    title: t("Atemzug", "Breath")
    thought: t(
        "Musik begleitet den Körper meistens von außen. Hier ist die Lunge der Regler: wer einatmet, öffnet den Klang, wer ausatmet, schließt ihn. Ein ruhiges Stück genügt, und der Atem wird hörbar.",
        "Music mostly accompanies the body from outside. Here the lung is the control: breathing in opens the sound, breathing out closes it. One calm song is enough, and the breath becomes audible.")
    needs: t(
        "Das laufende Stück; läuft keins, das ruhigste aus der Energie von AudioMuse, ohne diese eines aus dem Regal. Das Stück behält sein Tempo.",
        "The song that plays; with none, the calmest by AudioMuse's energy, without that one from the shelf. The song keeps its tempo.")

    // The breath: lung 0 (empty) to 1 (full). It fills slowly while held, empties a bit faster.
    readonly property real lungEmpty: 0.3
    readonly property real fillRate: 0.5
    readonly property real emptyRate: 0.45
    // The guide: one breath in 11 s, as large as the lung gets at most (0.65..1 of the circle).
    readonly property real guideSeconds: 11
    readonly property real guideLow: 0.3
    readonly property real guideSpan: 0.7
    // The song's gain and low-pass over the lung (concept: out 0.15 and 250 Hz, in 0.8 and 9 kHz).
    readonly property real gainOut: 0.15
    readonly property real gainSpan: 0.65
    readonly property real lowpassOut: 250
    readonly property real lowpassSpan: 9000
    readonly property int sceneMs: 250
    readonly property real glideS: 0.3
    readonly property int ringCount: 5
    readonly property real cyclesKept: 3
    // A pause between two breaths longer than this starts the measure anew.
    readonly property real cycleMaxS: 30
    readonly property int shelfCount: 12
    readonly property real fullAt: 0.85

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []

    property var calm: null
    // Where the song comes from: "carried", "muse" (calmest), "playing", "shelf".
    property string origin: ""
    property bool asked: false

    property bool held: false
    property bool started: false
    property real lung: lungEmpty
    property real clock: 0
    property real lastIn: 0
    property var cycles: []
    property string lastSent: ""

    readonly property real openness: (lung - lungEmpty) / (1 - lungEmpty)
    readonly property real gain: gainOut + gainSpan * openness
    readonly property real lowpass: lowpassOut + lowpassSpan * openness * openness
    readonly property real cycleS: cycles.length > 0
        ? cycles.reduce(function (a, b) { return a + b }, 0) / cycles.length : 0
    readonly property real guide: guideLow + guideSpan
        * (0.65 + 0.35 * Math.sin(clock * 2 * Math.PI / guideSeconds - Math.PI / 2))
    readonly property string word: held ? t("einatmen", "breathe in")
        : started ? t("ausatmen", "breathe out") : t("gedrückt\nhalten", "hold to\nbreathe")

    // Ring geometry, from the room the page has: the outermost ring (1.48 x) stays inside.
    readonly property real cx: field.width / 2
    readonly property real cy: field.height / 2
    readonly property real radius: Math.min(field.width, field.height) * 0.33

    function down() {
        if (calm === null) {
            return
        }
        if (lastIn > 0 && clock - lastIn < cycleMaxS) {
            cycles = cycles.concat([clock - lastIn]).slice(-cyclesKept)
        } else if (lastIn > 0) {
            cycles = []
        }
        lastIn = clock
        held = true
        started = true
    }

    function up() {
        held = false
    }

    function advance(dt) {
        clock += dt
        var rate = held ? fillRate : emptyRate
        lung += ((held ? 1 : lungEmpty) - lung) * Math.min(1, dt * rate)
        sky.requestPaint()
    }

    // The breath as a scene: the one song, its level and low-pass.
    function send() {
        if (calm === null || !started) {
            return
        }
        var json = JSON.stringify([{
            id: calm.id,
            gain: Number(gain.toFixed(2)),
            strip: { lowpass: Math.round(lowpass) }
        }])
        if (json === lastSent) {
            return
        }
        lastSent = json
        app.scene(json, glideS)
    }

    function pickCalm() {
        var best = null
        songs.forEach(function (s) {
            if (s.energy !== undefined && s.energy !== null && (best === null || s.energy < best.energy)) {
                best = s
            }
        })
        if (best === null) {
            return false
        }
        calm = best
        origin = "muse"
        begin()
        return true
    }

    // Without a catalog: the song that plays, else the first song of a shelf.
    function fallback() {
        if (song) {
            calm = song
            origin = "playing"
            begin()
            return
        }
        load.request = app.loadShelf("random", shelfCount)
    }

    function pickShelf() {
        var albums = app.shelf ? JSON.parse(app.shelf) : []
        for (var i = 0; i < albums.length; i++) {
            if (albums[i].songs.length > 0) {
                calm = albums[i].songs[0]
                origin = "shelf"
                break
            }
        }
        begin()
    }

    function begin() {
        if (calm === null || act === "" || started) {
            return
        }
        started = true
        held = act === "in"
        lung = held ? fullAt : lungEmpty + 0.1
        cycles = [6.2, 5.8, 6.4]
        send()
    }

    // Without AudioMuse there is no catalog to wait for: go to the fallback at once. Before the
    // player is open `muse` is not known: the catalog load waits for the player, and if none
    // opens it fails with the reason (the fallback then fails with it too).
    function search() {
        if (calm !== null || asked) {
            return
        }
        asked = true
        if (app.ready && !app.muse) {
            fallback()
            return
        }
        load.request = app.loadCatalog(300)
    }

    // The carried song sounds on unchanged until the first breath.
    function takeCarried() {
        calm = carried
        origin = "carried"
        app.scene(JSON.stringify([{ id: carried.id, gain: 1 }]), glideS)
        begin()
    }

    Component.onCompleted: {
        if (carried) {
            takeCarried()
        }
        search()
        stage.forceActiveFocus()
    }

    Connections {
        target: page.app
        // `ready` and `muse` are set one after the other: look once both are in.
        function onReadyChanged() { Qt.callLater(page.search) }
    }

    // The calmest song of the catalog; without one, what plays, else a shelf. A failed load
    // leaves its property as an earlier load left it: it is not read.
    LoadState {
        id: load
        app: page.app
        display: page.calm === null
        blank: page.calm === null
        loadingTitle: page.t("Suche ein ruhiges Stück", "Looking for a calm song")
        emptyTitle: page.t("Kein Stück zum Atmen", "No song to breathe with")
        emptyText: page.app.ready && !page.app.muse
            ? page.t("AudioMuse-AI fehlt, und aus dem Regal kam kein Stück.",
                     "AudioMuse-AI is missing, and the shelf gave no song.")
            : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        onFinished: function (kind, outcome) {
            if (kind === "shelf") {
                if (outcome !== "failed") {
                    page.pickShelf()
                }
                return
            }
            if (outcome === "failed" || !page.pickCalm()) {
                page.fallback()
            }
        }
    }

    Timer {
        interval: page.sceneMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.send()
    }

    // One tick per frame: the breath and the guide move.
    FrameAnimation {
        running: page.calm !== null && page.visible
        onTriggered: page.advance(frameTime)
    }

    Item {
        id: stage
        anchors.fill: parent
        visible: page.calm !== null
        focus: true
        Keys.onSpacePressed: function (e) {
            if (!e.isAutoRepeat) {
                page.down()
            }
        }
        // A release that never arrives (the focus moved while the key was held) is one too.
        onActiveFocusChanged: {
            if (!activeFocus) {
                page.up()
            }
        }
        Keys.onReleased: function (e) {
            if (e.key === Qt.Key_Space && !e.isAutoRepeat) {
                page.up()
            }
        }

        Item {
            id: field
            anchors { left: parent.left; right: parent.right; top: parent.top; bottom: readings.top }

            Canvas {
                id: sky
                anchors.fill: parent
                onWidthChanged: requestPaint()
                onHeightChanged: requestPaint()

                onPaint: {
                    var c = getContext("2d")
                    c.clearRect(0, 0, width, height)

                    // The guide, dashed: breathe along.
                    c.strokeStyle = KanteStyle.mutedTextColor
                    c.lineWidth = KanteStyle.lineWidth
                    c.setLineDash([KanteStyle.unit(4), KanteStyle.unit(6)])
                    c.beginPath()
                    c.arc(page.cx, page.cy, page.radius * page.guide, 0, 2 * Math.PI)
                    c.stroke()
                    c.setLineDash([])

                    // Your lung: soft rings, the outer ones fainter, the inner edge sharp.
                    c.fillStyle = KanteStyle.accentColor
                    for (var i = page.ringCount - 1; i >= 0; i--) {
                        c.globalAlpha = 0.05 + 0.07 * (page.ringCount - 1 - i) * page.openness
                        c.beginPath()
                        c.arc(page.cx, page.cy, page.radius * page.lung * (1 + i * 0.12), 0, 2 * Math.PI)
                        c.fill()
                    }
                    c.globalAlpha = 1
                    c.strokeStyle = KanteStyle.accentColor
                    c.lineWidth = KanteStyle.lineWidth * 2
                    c.beginPath()
                    c.arc(page.cx, page.cy, page.radius * page.lung, 0, 2 * Math.PI)
                    c.stroke()
                }
            }

            QQC2.Label {
                textFormat: Text.PlainText
                x: page.cx - width / 2
                y: page.cy - height / 2
                text: page.word
                horizontalAlignment: Text.AlignHCenter
                // Its corners stay inside the lung at its smallest.
                scale: Math.min(1, 2 * page.radius * page.lungEmpty * 0.95 / Math.max(1, Math.hypot(contentWidth, contentHeight)))
                color: KanteStyle.textColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.3)
            }
        }

        MouseArea {
            anchors.fill: field
            cursorShape: Qt.PointingHandCursor
            onPressed: {
                stage.forceActiveFocus()
                page.down()
            }
            onReleased: page.up()
            onCanceled: page.up()
        }

        // What the lines and rings mean.
        Column {
            anchors { left: parent.left; top: parent.top; margins: page.margin; topMargin: page.headRoom }
            spacing: Kirigami.Units.smallSpacing / 2

            Key { dot: KanteStyle.mutedTextColor; ring: true; label: page.t("gestrichelt: Vorgabe, ein Atemzug in 11 s", "dashed: guide, one breath in 11 s") }
            Key { dot: KanteStyle.accentColor; label: page.t("Ringe: deine Lunge, groß = Klang offen", "rings: your lung, large = sound open") }
        }

        ColumnLayout {
            id: readings
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: page.margin }
            spacing: Kirigami.Units.smallSpacing / 2

            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: page.calm ? page.calm.title + " · " + page.calm.artist : ""
                color: KanteStyle.textColor
                elide: Text.ElideRight
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
                text: page.origin === "carried" ? page.t("das laufende Stück", "the song that was playing")
                    : page.origin === "muse" ? page.t("das ruhigste Stück der Sammlung (AudioMuse)", "the calmest song of the library (AudioMuse)")
                    : page.origin === "playing" ? page.t("AudioMuse-AI fehlt: das laufende Stück", "AudioMuse-AI is missing: the song that was playing")
                    : page.t("AudioMuse-AI fehlt: ein Stück aus dem Regal", "AudioMuse-AI is missing: a song from the shelf")
            }
            // The readings: the measured breath, and what it does to the song.
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                color: KanteStyle.textColor
                wrapMode: Text.WordWrap
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                text: page.t("Atemzug: ", "Breath: ")
                    + (page.cycleS > 0 ? page.cycleS.toFixed(1) + " s · " + (60 / page.cycleS).toFixed(1) + page.t(" pro Minute", " per minute") : "–")
                    + "   " + page.t("Pegel ", "Level ") + Math.round(page.gain * 100) + " %"
                    + "   " + page.t("Tiefpass ", "Low-pass ") + (page.lowpass / 1000).toFixed(1) + " kHz"
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
                text: page.t("Das Stück behält sein Tempo.", "The song keeps its tempo.")
            }
        }
    }

    // One line of the legend: a dot (or a ring) and what it stands for.
    component Key: Row {
        property color dot
        property string label
        property bool ring: false
        spacing: Kirigami.Units.smallSpacing

        Rectangle {
            width: KanteStyle.markerSize * 1.5
            height: width
            radius: width / 2
            anchors.verticalCenter: parent.verticalCenter
            color: parent.ring ? "transparent" : parent.dot
            border.width: parent.ring ? KanteStyle.lineWidth * 2 : 0
            border.color: parent.dot
        }
        QQC2.Label {
            textFormat: Text.PlainText
            text: parent.label
            color: KanteStyle.textColor
            font: Kirigami.Theme.smallFont
        }
    }
}
