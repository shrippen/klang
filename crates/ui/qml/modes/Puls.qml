import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Puls: the person taps a tempo (pointer or Space); after three taps the bpm shows, the song
// nearest in tempo plays, and a heart beats. Every song sits on a labelled tempo ring.
// The heart beats with the music it hears: on every beat heard it swells (lub-dub) and a
// wave leaves it across the skin; when no beat is heard yet it beats the tapped tempo.
//
//          60  80  100            the ring runs like a gauge, from lower left
//       .  .  . ' '  .  .  120    over the top to lower right
//      .     (  96  )      .
//       '  .  heart  .  '  160
//
// Music never stops: the tempo goes on choosing. When a song ends, the next one is of the
// tapped tempo (a queue of three is kept ahead), not only the one after a tap; only a new
// tap moves the tempo. Without taps the core hands over to alike songs.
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

    // The mode's own palette (sketch 09): skin, blood, ink.
    readonly property color skinColor: "#f6cfc4"
    readonly property color bloodColor: "#9d0f2a"
    readonly property color inkColor: "#3a0812"
    readonly property color deepColor: "#4c0a18"
    readonly property color litColor: "#ff8a98"
    readonly property color echoColor: "#e0602a"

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
    // The heart: swell decay per second, the second thump ("dub") and its weight.
    readonly property real kickDecay: 9
    readonly property real dubWeight: 0.45
    readonly property real dubWidth: 0.07
    readonly property real dubShare: 0.35
    readonly property real dubMax: 0.28
    // Beats heard count as live this long; their spacing is read between 0.3 and 1.5 s.
    readonly property real liveSeconds: 1.5
    readonly property real heardGapMin: 0.3
    readonly property real heardGapMax: 1.5
    readonly property real restPeriod: 1
    // After a tap the page animates this long, even before a beat is heard.
    readonly property int tapAnimMs: 4000
    // Songs of the tapped tempo kept queued ahead, and how many played songs are not repeated.
    readonly property int queueAhead: 3
    readonly property int recentKept: 12
    // The dots sit on this many tracks inside the ring, so close tempos do not cover each other.
    readonly property int lanes: 4
    // Songs within this many bpm of the tapped tempo are drawn larger.
    readonly property real nearBpm: 6
    readonly property real hoverReach: Kirigami.Units.gridUnit * 1.2

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []
    readonly property string songId: song ? song.id : ""

    property var taps: []
    property real bpm: 0
    property real lastTap: 0
    property real now: Date.now() / 1000
    property real heardAt: 0
    property real heardGap: restPeriod
    property bool tapping: false
    property var recent: []
    property var match: null
    property var pointed: null

    // Beat state, from what is heard, else from the tapped tempo.
    readonly property bool live: now - heardAt < liveSeconds
    readonly property real period: live ? heardGap : (bpm > 0 ? 60 / bpm : restPeriod)
    readonly property real age: live ? now - heardAt : (bpm > 0 ? (now - lastTap) % period : now - lastTap)
    readonly property real kick: swell(age, period)
    readonly property bool animate: !paused && (bpm > 0 || songId !== "" || tapping)

    // Ring geometry, from the room the page has.
    readonly property real cx: ring.width / 2
    readonly property real cy: ring.height * 0.46
    readonly property real radius: Math.min(ring.width * 0.4, ring.height * 0.38)

    // The heart's swell at `t` seconds after a beat: a full thump, then a smaller second one.
    function swell(t, beat) {
        var dubAt = Math.min(dubMax, beat * dubShare)
        var dub = Math.pow((t - dubAt) / dubWidth, 2)
        return Math.min(1, Math.exp(-t * kickDecay) + dubWeight * Math.exp(-dub))
    }

    function angle(value) {
        var v = Math.max(bpmMin, Math.min(bpmMax, value))
        return arcFrom + (v - bpmMin) / (bpmMax - bpmMin) * arcSpan
    }

    function laneRadius(i) {
        return radius - KanteStyle.unit(10) - (i % lanes) * KanteStyle.unit(8)
    }

    function dotX(song, i) {
        return cx + Math.cos(angle(song.bpm)) * laneRadius(i)
    }

    function dotY(song, i) {
        return cy + Math.sin(angle(song.bpm)) * laneRadius(i)
    }

    function tap() {
        var t = Date.now() / 1000
        if (taps.length > 0 && t - taps[taps.length - 1] > gapMax) {
            taps = []
        }
        taps = taps.concat([t]).slice(-tapsKept)
        lastTap = t
        now = t
        heardAt = 0
        tapping = true
        tapTimer.restart()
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
        if (id === "") {
            return
        }
        if (!match || match.id !== id) {
            match = songs.find(function (s) { return s.id === id }) || null
            app.fadeTo(id, fadeSeconds)
        }
        queueTempo()
    }

    // What follows the song now: songs of the tapped tempo, not played lately.
    function queueTempo() {
        if (bpm <= 0 || !match) {
            return
        }
        var skip = recent.concat([match.id])
        var ahead = []
        for (var i = 0; i < queueAhead; i++) {
            var id = app.byTempo(bpm, JSON.stringify(skip))
            if (id === "") {
                break
            }
            skip.push(id)
            ahead.push(id)
        }
        app.queueList(JSON.stringify(ahead))
    }

    // A new song sounds (the one chosen, or the queue went on): it becomes the match, the queue is topped up.
    function songStarted() {
        if (songId === "") {
            return
        }
        recent = recent.concat([songId]).slice(-recentKept)
        var started = songs.find(function (s) { return s.id === songId })
        if (bpm <= 0 || !started) {
            return
        }
        match = started
        queueTempo()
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

    function hurry() {
        if (window && window.arg("--hurry", "") !== "") {
            hurryTimer.restart()
        }
    }

    function begin() {
        if (act === "" || songs.length === 0 || bpm > 0) {
            return
        }
        lastTap = Date.now() / 1000
        setTempo(Number(act))
    }

    onSongsChanged: begin()
    onSongIdChanged: {
        songStarted()
        hurry()
    }
    Component.onCompleted: {
        app.loadCatalog(300)
        begin()
        stage.forceActiveFocus()
    }

    // One beat heard: the heart answers it.
    Connections {
        target: page.app
        function onBeatsChanged() {
            var t = Date.now() / 1000
            var gap = t - page.heardAt
            if (gap > page.heardGapMin && gap < page.heardGapMax) {
                page.heardGap = gap
            }
            page.heardAt = t
            page.now = t
        }
    }

    // Screenshot hook (demo build only): --hurry 1 jumps each song to its last seconds, so a
    // session walks through fast.
    Timer {
        id: hurryTimer
        interval: 4000
        onTriggered: page.app.seek(Math.max(0, page.status.length - 5))
    }

    Timer {
        id: tapTimer
        interval: page.tapAnimMs
        onTriggered: page.tapping = false
    }

    // One tick per frame while something moves; an idle page draws nothing.
    FrameAnimation {
        running: page.animate
        onTriggered: page.now = Date.now() / 1000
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

        // The skin, with waves leaving the heart on every beat.
        ShaderEffect {
            anchors.fill: parent
            property real time: page.now % 3600
            property real aspect: width / Math.max(1, height)
            property real age: page.age
            property real period: page.period
            property real kick: page.kick
            property real level: page.app.level
            property real echo: page.live ? 1 : 0
            property real cx: page.cx / Math.max(1, width)
            property real cy: page.cy / Math.max(1, height)
            property real radius: page.radius / Math.max(1, height)
            property color skin: page.skinColor
            property color blood: page.bloodColor
            property color deep: page.deepColor
            property color heard: page.echoColor
            fragmentShader: "qrc:/klang/shaders/puls-field.frag.qsb"
        }

        Item {
            id: ring
            anchors { fill: parent; bottomMargin: Kirigami.Units.gridUnit * 4 }

            // The scale arc, its ticks, the filled part up to the tapped tempo and the pointer.
            Canvas {
                id: scale
                anchors.fill: parent
                property int stamp: page.bpm
                onStampChanged: requestPaint()
                onWidthChanged: requestPaint()
                onHeightChanged: requestPaint()

                onPaint: {
                    var c = getContext("2d")
                    c.clearRect(0, 0, width, height)
                    c.strokeStyle = page.inkColor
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
                    c.strokeStyle = page.bloodColor
                    c.lineCap = "round"
                    c.lineWidth = KanteStyle.lineWidth * 4
                    c.beginPath()
                    c.arc(page.cx, page.cy, page.radius, page.arcFrom, p)
                    c.stroke()
                    c.lineWidth = KanteStyle.lineWidth * 3
                    c.beginPath()
                    c.moveTo(page.cx + Math.cos(p) * page.radius * 0.66, page.cy + Math.sin(p) * page.radius * 0.66)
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
                    color: page.inkColor
                    font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                }
            }

            QQC2.Label {
                x: page.cx - width / 2
                y: page.cy + page.radius * 0.88
                text: page.t("SCHLÄGE PRO MINUTE", "BEATS PER MINUTE")
                color: page.inkColor
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
            }

            // Every song at its tempo; the ones close to yours are larger. One canvas, drawn again
            // only when the tempo or the size changes.
            Canvas {
                id: dots
                anchors.fill: parent
                property int stamp: page.bpm
                onStampChanged: requestPaint()
                onWidthChanged: requestPaint()
                onHeightChanged: requestPaint()
                Component.onCompleted: requestPaint()

                onPaint: {
                    var c = getContext("2d")
                    c.clearRect(0, 0, width, height)
                    var small = KanteStyle.markerSize / 2
                    page.songs.forEach(function (s, i) {
                        var near = page.bpm > 0 && Math.abs(s.bpm - page.bpm) < page.nearBpm
                        c.fillStyle = near ? page.bloodColor : page.inkColor
                        c.globalAlpha = near ? 0.85 : 0.4
                        c.beginPath()
                        c.arc(page.dotX(s, i), page.dotY(s, i), near ? small * 1.8 : small, 0, 2 * Math.PI)
                        c.fill()
                    })
                }
            }

            // The pointed song, and the one that plays.
            Rectangle {
                readonly property int at: page.pointed ? page.songs.indexOf(page.pointed) : -1
                visible: at >= 0
                width: KanteStyle.markerSize * 3
                height: width
                radius: width / 2
                x: page.pointed ? page.dotX(page.pointed, at) - width / 2 : 0
                y: page.pointed ? page.dotY(page.pointed, at) - height / 2 : 0
                color: "transparent"
                border.width: KanteStyle.lineWidth * 2
                border.color: page.inkColor
            }

            Rectangle {
                readonly property int at: page.match ? page.songs.findIndex(function (s) { return s.id === page.match.id }) : -1
                visible: at >= 0
                width: KanteStyle.markerSize * 2.5
                height: width
                radius: width / 2
                x: page.match ? page.dotX(page.match, at) - width / 2 : 0
                y: page.match ? page.dotY(page.match, at) - height / 2 : 0
                color: page.echoColor
                border.width: KanteStyle.lineWidth * 2
                border.color: page.inkColor
                scale: 1 + page.kick * 0.5
            }

            // The heart.
            ShaderEffect {
                id: heart
                x: page.cx - width / 2
                y: page.cy - height / 2
                width: page.radius * 1.9
                height: width
                property real time: page.now % 3600
                property real kick: page.kick
                property color blood: page.bloodColor
                property color lit: page.litColor
                property color deep: page.deepColor
                fragmentShader: "qrc:/klang/shaders/puls-heart.frag.qsb"

                QQC2.Label {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: parent.height * 0.38 - height / 2
                    text: page.bpm > 0 ? page.bpm : "···"
                    color: page.skinColor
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

        // What the colours mean.
        Column {
            anchors { left: parent.left; top: parent.top; margins: Kirigami.Units.largeSpacing }
            spacing: Kirigami.Units.smallSpacing / 2

            Key { dot: page.inkColor; label: page.t("Stück bei seinem Tempo", "Song at its tempo") }
            Key { dot: page.echoColor; label: page.t("das gewählte Stück", "the chosen song") }
            Key { dot: page.bloodColor; label: page.t("dein Takt, Stücke in seiner Nähe", "your beat, songs near it") }
            Key { dot: page.live ? page.echoColor : page.bloodColor; ring: true; label: page.t("Welle: ein Schlag, gehört oder getippt", "Wave: one beat, heard or tapped") }
        }

        ColumnLayout {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Kirigami.Units.largeSpacing }
            spacing: Kirigami.Units.smallSpacing / 2

            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: page.match ? page.match.title : page.t("Tippe deinen Takt", "Tap your beat")
                color: page.inkColor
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
                color: page.inkColor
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
            color: page.inkColor
            font: Kirigami.Theme.smallFont
        }
    }
}
