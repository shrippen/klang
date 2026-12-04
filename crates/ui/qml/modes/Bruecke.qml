import QtQuick
import QtQuick.Shapes
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Bruecke: a map of the library (valence x energy), drawn as water: dark and deep on the left,
// bright and shallow on the right, glassy at the bottom, choppy at the top. Tap a start (it
// plays), tap a target: the stepping stones between them play in order, the player mixes
// them. The path is drawn as you walk it: solid behind you, dashed ahead, and the walker
// moves along it with the song, leaving a wake.
//
//   still/laut ^   .   . 3--4
//              |  1--2  .   5   <- stones, numbered in playing order
//              |  .  .    . 6 Ziel
//              +-----------------> dunkel/hell
//
// Music never stops, and neither does the path: when the last stone sounds, the far shore
// becomes the new start and a new far shore is chosen further along the same heading (it
// turns when the map's edge is in the way); its stones are queued behind the song. Staying
// on the island would repeat what the person already heard; a bridge asks for a new shore.
// If no way is found, the core carries on with alike songs.
//
// Screenshot hooks (demo build only): --hurry 1 walks through fast; --act path picks the darkest, quietest song as start and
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

    // The mode's own palette (sketch 12): pale ground, ink, an orange path; water and rock.
    readonly property color groundColor: "#e4ecf2"
    readonly property color inkColor: "#17263a"
    readonly property color pathColor: "#e5502b"
    readonly property color deepColor: "#4f86ad"
    readonly property color shallowColor: "#c4e6e6"
    readonly property color foamColor: "#ffffff"
    readonly property color rockColor: "#8d8b84"
    readonly property color rockLitColor: "#e2dfd3"
    readonly property color padColor: "#1f5d63"

    // Stones between start and target, and the fade between them.
    readonly property int steps: 5
    readonly property real fadeSeconds: 3
    readonly property real hoverReach: Kirigami.Units.gridUnit * 1.5
    // Room kept inside the frame so a song on the edge is still whole.
    readonly property real inset: Kirigami.Units.gridUnit
    // After the last stone began, the path goes on this much later (ms); a new far shore lies
    // `shoreReach` away in the map, at least `shoreMargin` from its edge, and the heading turns
    // by these angles (degrees) in this order until one fits.
    readonly property int arriveMs: 2500
    readonly property real shoreReach: 0.5
    readonly property real shoreMargin: 0.05
    readonly property var turns: [0, 45, -45, 90, -90, 135, -135, 180]
    // Ambient frame step with music and without.
    readonly property int tickMs: 33
    readonly property int tickIdleMs: 66
    readonly property real stoneScale: 5

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []
    readonly property string songId: song ? song.id : ""

    property var from: null
    property var target: null
    // The songs of the leg in playing order, the start first; `trail` holds the stones of the
    // legs before it, `walked` the whole way so far.
    property var stones: []
    property var trail: []
    property var pointed: null
    property string note: ""
    property real clock: 0

    // 0 pick the start, 1 pick the target, 2 the path is playing.
    readonly property int phase: from === null ? 0 : (stones.length === 0 ? 1 : 2)
    readonly property int stone: song ? stones.findIndex(function (s) { return s.id === song.id }) : -1
    readonly property bool arrived: stones.length > 0 && stone === stones.length - 1
    // How far the walker is from stone `stone` to the next, by the song's own progress.
    readonly property real fraction: status.length > 0 ? Math.max(0, Math.min(1, status.position / status.length)) : 0
    readonly property real walkerX: walk(true)
    readonly property real walkerY: walk(false)
    readonly property var behind: trailPoints().concat(stonePoints(0, stone + 1), stone >= 0 && !arrived ? [Qt.point(walkerX, walkerY)] : [])
    readonly property var ahead: stone < 0 ? stonePoints(0, stones.length)
        : (arrived ? [] : [Qt.point(walkerX, walkerY)].concat(stonePoints(stone + 1, stones.length)))

    function px(s) { return inset + s.valence * (frame.width - 2 * inset) }
    function py(s) { return inset + (1 - s.energy) * (frame.height - 2 * inset) }

    function stonePoints(from, to) {
        return stones.slice(from, to).map(function (s) { return Qt.point(px(s), py(s)) })
    }

    function trailPoints() {
        return trail.map(function (s) { return Qt.point(px(s), py(s)) })
    }

    // The walker's coordinate: on stone `stone`, moving toward the next as the song plays.
    function walk(horizontal) {
        if (stone < 0) {
            return 0
        }
        var a = stones[stone]
        var b = stones[Math.min(stone + 1, stones.length - 1)]
        var f = arrived ? 0 : fraction
        return horizontal ? px(a) + (px(b) - px(a)) * f : py(a) + (py(b) - py(a)) * f
    }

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

    function byId(id) {
        return songs.find(function (s) { return s.id === id })
    }

    function begin(song) {
        from = song
        target = null
        stones = []
        trail = []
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
        stones = ids.map(byId).filter(function (s) { return s })
        note = ""
        app.playList(JSON.stringify(ids), fadeSeconds, "next")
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
            trail = []
        }
    }

    // A far shore further along the heading of the last step; the heading turns when the
    // map's edge is in the way. Songs already walked are not chosen.
    function newShore() {
        var last = stones[stones.length - 1]
        var before = stones.length > 1 ? stones[stones.length - 2] : from
        var heading = Math.atan2(last.energy - before.energy, last.valence - before.valence)
        var skip = JSON.stringify(trail.concat(stones).map(function (s) { return s.id }))
        for (var i = 0; i < turns.length; i++) {
            var a = heading + turns[i] * Math.PI / 180
            var v = last.valence + Math.cos(a) * shoreReach
            var e = last.energy + Math.sin(a) * shoreReach
            if (Math.min(v, e) < shoreMargin || Math.max(v, e) > 1 - shoreMargin) {
                continue
            }
            var found = byId(app.nearest(v, e, skip))
            if (found) {
                return found
            }
        }
        return null
    }

    // The path goes on: the shore reached is the start of the next leg.
    function goOn() {
        if (!arrived) {
            return
        }
        var shore = newShore()
        var last = stones[stones.length - 1]
        var rest = shore ? JSON.parse(app.bridgePath(last.id, shore.id, steps)) : []
        if (rest.length === 0) {
            note = t("Das Ufer ist erreicht; ähnliche Stücke tragen weiter.", "The shore is reached; alike songs carry on.")
            return
        }
        var ids = rest[0] === last.id ? rest.slice(1) : rest
        trail = trail.concat(stones.slice(0, -1))
        from = last
        target = shore
        stones = [last].concat(ids.map(byId).filter(function (s) { return s }))
        app.queueList(JSON.stringify(ids))
    }

    function hurry() {
        if (window && window.arg("--hurry", "") !== "") {
            hurryTimer.restart()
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
    onSongIdChanged: hurry()
    onArrivedChanged: {
        if (arrived) {
            arriveTimer.restart()
        }
    }
    Component.onCompleted: {
        app.loadCatalog(300)
        demo()
    }

    // Screenshot hook (demo build only): --hurry 1 jumps each song to its last seconds, so a
    // session walks through fast.
    Timer {
        id: hurryTimer
        interval: 4000
        onTriggered: page.app.seek(Math.max(0, page.status.length - 5))
    }

    Timer {
        id: arriveTimer
        interval: page.arriveMs
        onTriggered: page.goOn()
    }

    // The ambient clock of the water and the stones.
    Timer {
        interval: page.song !== null ? page.tickMs : page.tickIdleMs
        running: !page.paused
        repeat: true
        onTriggered: page.clock += interval / 1000
    }

    Rectangle {
        anchors.fill: parent
        color: page.groundColor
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
                Caption {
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

                Item {
                    id: frame
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true

                    // The water.
                    ShaderEffect {
                        anchors.fill: parent
                        property real time: page.clock
                        property real aspect: width / Math.max(1, height)
                        property real level: page.paused ? 0 : page.app.level
                        property real high: page.paused ? 0 : page.app.high
                        property real wx: page.stone >= 0 ? page.walkerX / Math.max(1, width) : 0.5
                        property real wy: page.stone >= 0 ? page.walkerY / Math.max(1, height) : 0.5
                        property real wake: page.phase === 2 && !page.paused ? 1 : 0
                        property color deep: page.deepColor
                        property color shallow: page.shallowColor
                        property color foam: page.foamColor
                        fragmentShader: "qrc:/klang/shaders/bruecke-water.frag.qsb"
                    }

                    // Every song as a leaf on the water: one canvas, drawn again when the
                    // size or the phase changes.
                    Canvas {
                        id: leaves
                        anchors.fill: parent
                        property int stamp: page.phase + page.songs.length
                        onStampChanged: requestPaint()
                        onWidthChanged: requestPaint()
                        onHeightChanged: requestPaint()

                        onPaint: {
                            var c = getContext("2d")
                            c.clearRect(0, 0, width, height)
                            c.fillStyle = page.padColor
                            c.globalAlpha = page.phase === 2 ? 0.4 : 0.7
                            var r = KanteStyle.markerSize * 0.6
                            page.songs.forEach(function (s) {
                                c.beginPath()
                                c.arc(page.px(s), page.py(s), r, 0, 2 * Math.PI)
                                c.fill()
                            })
                        }
                    }

                    // The way ahead, dashed; the way behind, solid.
                    Shape {
                        anchors.fill: parent
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            strokeColor: page.pathColor
                            strokeWidth: KanteStyle.lineWidth * 2
                            strokeStyle: ShapePath.DashLine
                            dashPattern: [2, 3]
                            fillColor: "transparent"
                            capStyle: ShapePath.RoundCap
                            joinStyle: ShapePath.RoundJoin
                            PathPolyline { path: page.ahead }
                        }
                        ShapePath {
                            strokeColor: page.pathColor
                            strokeWidth: KanteStyle.lineWidth * 3
                            fillColor: "transparent"
                            capStyle: ShapePath.RoundCap
                            joinStyle: ShapePath.RoundJoin
                            PathPolyline { path: page.behind }
                        }
                    }

                    // Stones of the legs before this one, small and worn.
                    Repeater {
                        model: page.trail
                        delegate: Rectangle {
                            required property var modelData
                            width: KanteStyle.markerSize * 1.6
                            height: width
                            radius: width / 2
                            x: page.px(modelData) - width / 2
                            y: page.py(modelData) - height / 2
                            color: page.rockColor
                            border.width: KanteStyle.lineWidth
                            border.color: page.pathColor
                        }
                    }

                    // The stones, numbered in playing order; the one that sounds sends rings.
                    Repeater {
                        model: page.stones
                        delegate: ShaderEffect {
                            id: rock
                            required property var modelData
                            required property int index
                            readonly property bool playing: index === page.stone
                            width: KanteStyle.markerSize * page.stoneScale * 3
                            height: width
                            x: page.px(modelData) - width / 2
                            y: page.py(modelData) - height / 2
                            property real time: page.clock
                            property real glow: playing && !page.paused ? 1 : 0
                            property real level: page.app.level
                            property real seed: index * 0.37 + 0.1
                            property color stone: page.rockColor
                            property color lit: page.rockLitColor
                            property color ring: page.pathColor
                            fragmentShader: "qrc:/klang/shaders/bruecke-stone.frag.qsb"

                            Behavior on glow { NumberAnimation { duration: 400 } }

                            QQC2.Label {
                                anchors.centerIn: parent
                                text: rock.index + 1
                                color: rock.playing ? page.pathColor : page.inkColor
                                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize, true)
                            }
                        }
                    }

                    // The walker, with the music's beat in it.
                    Rectangle {
                        visible: page.stone >= 0
                        width: KanteStyle.markerSize * 2 * (1 + (page.paused ? 0 : page.app.low) * 0.5)
                        height: width
                        radius: width / 2
                        x: page.walkerX - width / 2
                        y: page.walkerY - height / 2
                        color: page.pathColor
                        border.width: KanteStyle.lineWidth * 2
                        border.color: page.foamColor
                    }

                    // The point under the pointer.
                    Rectangle {
                        visible: page.pointed !== null
                        width: KanteStyle.markerSize * 3
                        height: width
                        radius: width / 2
                        x: page.pointed ? page.px(page.pointed) - width / 2 : 0
                        y: page.pointed ? page.py(page.pointed) - height / 2 : 0
                        color: "transparent"
                        border.width: KanteStyle.lineWidth * 2
                        border.color: page.inkColor
                    }

                    // Start and target by name, so the ends of the path are clear.
                    Repeater {
                        model: [{ song: page.from, de: "Start", en: "Start" }, { song: page.target, de: "Ziel", en: "Target" }]
                        delegate: Caption {
                            required property var modelData
                            visible: modelData.song !== null
                            x: modelData.song ? Math.min(page.px(modelData.song) + KanteStyle.markerSize * 2, frame.width - width - KanteStyle.markerSize) : 0
                            y: modelData.song ? page.py(modelData.song) - height - KanteStyle.markerSize * 2.5 : 0
                            text: page.t(modelData.de, modelData.en)
                            color: page.foamColor
                            style: Text.Outline
                            styleColor: page.inkColor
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

                    Rectangle {
                        anchors.fill: parent
                        color: "transparent"
                        border.width: KanteStyle.borderWidth
                        border.color: page.inkColor
                    }
                }

                // Valence axis.
                Caption {
                    Layout.alignment: Qt.AlignHCenter
                    text: page.t("dunkel ← Stimmung → hell", "dark ← mood → bright")
                }
            }
        }

        Row {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            Key { color: page.padColor; label: page.t("Stück", "Song") }
            Key { color: page.rockColor; ringColor: page.pathColor; label: page.t("Stein, Nummer = Reihenfolge", "Stone, number = order") }
            Key { color: page.pathColor; line: true; label: page.t("Weg: durchgezogen gegangen, gestrichelt voraus", "Path: solid walked, dashed ahead") }
        }

        QQC2.Label {
            Layout.fillWidth: true
            text: page.stone >= 0 ? page.song.title + " · " + page.song.artist : ""
            visible: page.phase === 2 && page.stone >= 0
            color: page.inkColor
            elide: Text.ElideRight
            font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
        }

        QQC2.Label {
            Layout.fillWidth: true
            color: page.inkColor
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
                var more = page.arrived ? page.t("Das Ufer ist erreicht, der Weg geht weiter.", "The shore is reached, the path goes on.")
                    : page.t("Tippe erneut für einen neuen Weg.", "Tap again for a new path.")
                return n + (n !== "" ? " · " : "") + more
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

    // A small mono caption in ink.
    component Caption: QQC2.Label {
        color: page.inkColor
        font.family: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize).family
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 1.5
    }

    // One entry of the legend: a dot (with a ring) or a line, and what it stands for.
    component Key: Row {
        property color color
        property color ringColor: color
        property bool line: false
        property string label
        spacing: Kirigami.Units.smallSpacing

        Rectangle {
            width: parent.line ? KanteStyle.markerSize * 3 : KanteStyle.markerSize * 1.6
            height: parent.line ? KanteStyle.lineWidth * 3 : width
            radius: height / 2
            anchors.verticalCenter: parent.verticalCenter
            color: parent.color
            border.width: parent.line ? 0 : KanteStyle.lineWidth * 2
            border.color: parent.ringColor
        }
        QQC2.Label {
            text: parent.label
            color: page.inkColor
            font: Kirigami.Theme.smallFont
        }
    }
}
