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
//        ' - . '       word inside: gedrückt halten / einatmen / ausatmen
//
// The song is the calmest of the catalog (AudioMuse energy); without AudioMuse the song that
// plays, else one from the shelf. The breath is sent as a scene (app.scene) with one part and
// its strip, glided. The player has no playback speed per song: the breath's tempo is only
// shown, the song keeps its own.
//
// Screenshot hook (demo build only): --act in | out shows the breath held or let go.
ModePage {
    id: page

    title: t("Atemzug", "Breath")
    thought: t(
        "Musik begleitet den Körper meistens von außen. Hier ist die Lunge der Regler: wer einatmet, öffnet den Klang, wer ausatmet, schließt ihn. Ein ruhiges Stück genügt, und der Atem wird hörbar.",
        "Music mostly accompanies the body from outside. Here the lung is the control: breathing in opens the sound, breathing out closes it. One calm song is enough, and the breath becomes audible.")
    needs: t(
        "Das ruhigste Stück aus der Energie von AudioMuse; ohne spielt das laufende Stück oder eines aus dem Regal. Der Atemzug soll später auch das Tempo des Stücks bestimmen, dafür fehlt dem Player eine Geschwindigkeit je Stück: es behält sein Tempo.",
        "The calmest song by AudioMuse's energy; without it the song that plays, or one from the shelf. The breath should later set the song's tempo too, but the player has no speed per song: it keeps its tempo.")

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
    // Where the song comes from: "muse" (calmest), "playing", "shelf".
    property string origin: ""
    property string waitFor: ""
    property bool seen: false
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
        : started ? t("ausatmen", "breathe out") : t("gedrückt halten", "hold to breathe")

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
        waitFor = ""
        begin()
        return true
    }

    // Without a catalog: the song that plays, else the first song of a shelf.
    function fallback() {
        if (song) {
            calm = song
            origin = "playing"
            waitFor = ""
            begin()
            return
        }
        waitFor = "shelf"
        app.loadShelf("random", shelfCount)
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
        waitFor = ""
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

    onSongsChanged: {
        if (waitFor === "catalog" && songs.length > 0) {
            pickCalm()
        }
    }

    // Without AudioMuse there is no catalog to wait for: go to the fallback at once.
    // Before the player is open `muse` is not known yet; onReadyChanged asks again.
    function search() {
        if (calm !== null || waitFor !== "catalog" || asked || !app.ready) {
            return
        }
        asked = true
        if (!app.muse) {
            fallback()
            return
        }
        app.loadCatalog(300)
    }

    Component.onCompleted: {
        waitFor = "catalog"
        search()
        stage.forceActiveFocus()
    }

    Connections {
        target: page.app
        // `ready` and `muse` are set one after the other: look once both are in.
        function onReadyChanged() { Qt.callLater(page.search) }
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
            if (page.waitFor === "shelf") {
                page.pickShelf()
                return
            }
            if (!page.pickCalm()) {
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
            anchors { fill: parent; bottomMargin: Kirigami.Units.gridUnit * 5 }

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
                x: page.cx - width / 2
                y: page.cy - height / 2
                text: page.word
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
            anchors { left: parent.left; top: parent.top; margins: Kirigami.Units.largeSpacing }
            spacing: Kirigami.Units.smallSpacing / 2

            Key { dot: KanteStyle.mutedTextColor; ring: true; label: page.t("gestrichelt: Vorgabe, ein Atemzug in 11 s", "dashed: guide, one breath in 11 s") }
            Key { dot: KanteStyle.accentColor; label: page.t("Ringe: deine Lunge, groß = Klang offen", "rings: your lung, large = sound open") }
        }

        ColumnLayout {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Kirigami.Units.largeSpacing }
            spacing: Kirigami.Units.smallSpacing / 2

            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: page.calm ? page.calm.title + " · " + page.calm.artist : ""
                color: KanteStyle.textColor
                elide: Text.ElideRight
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
            }
            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
                text: page.origin === "muse" ? page.t("das ruhigste Stück der Sammlung (AudioMuse)", "the calmest song of the library (AudioMuse)")
                    : page.origin === "playing" ? page.t("AudioMuse-AI fehlt: das laufende Stück", "AudioMuse-AI is missing: the song that was playing")
                    : page.t("AudioMuse-AI fehlt: ein Stück aus dem Regal", "AudioMuse-AI is missing: a song from the shelf")
            }
            // The readings: the measured breath, and what it does to the song.
            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                color: KanteStyle.textColor
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                text: page.t("Atemzug: ", "Breath: ")
                    + (page.cycleS > 0 ? page.cycleS.toFixed(1) + " s · " + (60 / page.cycleS).toFixed(1) + page.t(" pro Minute", " per minute") : "–")
                    + "   " + page.t("Pegel ", "Level ") + Math.round(page.gain * 100) + " %"
                    + "   " + page.t("Tiefpass ", "Low-pass ") + (page.lowpass / 1000).toFixed(1) + " kHz"
            }
            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
                text: page.t("Das Stück behält sein Tempo: der Player kann es noch nicht je Stück ändern.",
                             "The song keeps its tempo: the player cannot change it per song yet.")
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.calm === null
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: page.app.busy !== "" ? page.t("Suche ein ruhiges Stück", "Looking for a calm song")
                : page.t("Kein Stück zum Atmen", "No song to breathe with")
            text: page.app.busy !== "" ? ""
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt, und aus dem Regal kam kein Stück.",
                             "AudioMuse-AI is missing, and the shelf gave no song.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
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
            text: parent.label
            color: KanteStyle.textColor
            font: Kirigami.Theme.smallFont
        }
    }
}
