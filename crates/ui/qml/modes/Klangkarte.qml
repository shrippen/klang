import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Klangkarte: the collection as a landscape, 24 x 24 m. Calm below, wild above, sad to the
// left, bright to the right. The person walks; nothing is searched.
//
//        energy ↑
//     ┌───────────────┐   x = (valence - 0.5) * 24
//     │  ·    ·    ·  │   y = (energy  - 0.5) * 24
//     │ ·  ◎──╮  ·    │   ◎ the six nearest sound, each from its place
//     │    ·  ▲ you   │   ▲ the listener, always facing north (+y)
//     └───────────────┘ → valence
//
// The scene holds the six nearest songs at their place minus the listener's; the engine's
// fall-off does the rest. It is sent four times a second while walking.
//
// Screenshot hook (demo build only): --act wild | sad stands the listener there.
ModePage {
    id: page

    title: t("Klangkarte", "Sound map")
    thought: t(
        "Die Sammlung liegt als Landschaft aus: ruhig unten, wild oben, traurig links, hell rechts. Du suchst nicht, du gehst. Was nah ist, hörst du deutlich und aus seiner Richtung, Entferntes leise. Ähnlichkeit ist hier Nähe, die man hört.",
        "The collection is laid out as a landscape: calm at the bottom, wild at the top, sad to the left, bright to the right. You do not search, you walk. What is near you hear clearly and from its direction, what is far quietly. Similarity is nearness you hear.")
    needs: t(
        "Energie und Stimmung je Stück aus AudioMuse; Navidrome liefert nur den Stream. Mit Kopfhörern hörst du auch hinten und oben.",
        "Energy and mood per song from AudioMuse; Navidrome only delivers the stream. On headphones you also hear behind and above.")

    readonly property int catalogSize: 400
    // The map's side in metres.
    readonly property real sizeM: 24
    readonly property real halfM: sizeM / 2
    // Songs that sound at once.
    readonly property int heardCount: 6
    // Walking pace in m/s, and how far a key step goes in m.
    readonly property real paceMs: 2.2
    readonly property real keyStepM: 1.2
    readonly property int tickMs: 33
    // The scene goes out this often; sounding parts glide over `fadeS`.
    readonly property int sceneMs: 250
    readonly property real fadeS: 1
    // Songs start in the middle: between these shares of their length.
    readonly property real startFrom: 0.25
    readonly property real startSpan: 0.4
    // Pointer distance in px within which a dot answers the hover.
    readonly property real hoverReach: Kirigami.Units.gridUnit
    readonly property real arriveM: 0.05
    readonly property string hearingHint: t(
        "Mit Kopfhörern hörst du auch hinten und oben: Einstellungen, „Hören über“.",
        "On headphones you also hear behind and above: settings, “Listen on”.")
    readonly property string binauralHint: t(
        "Kopfhörer gewählt, aber binaurales Hören geht auf diesem Ausgabegerät nicht (meist weder 44,1 noch 48 kHz).",
        "Headphones chosen, but binaural hearing does not work on this output device (mostly neither 44.1 nor 48 kHz).")

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: {
        var list = app ? JSON.parse(app.catalog) : []
        return list.filter(function (s) { return typeof s.energy === "number" && typeof s.valence === "number" })
            .map(function (s) {
                return {
                    id: s.id, title: s.title, artist: s.artist,
                    x: (s.valence - 0.5) * sizeM, y: (s.energy - 0.5) * sizeM,
                    start: (s.duration || 0) * (startFrom + ((s.valence * 7.3 + s.energy * 3.1) % 1) * startSpan)
                }
            })
    }

    property real meX: 0
    property real meY: -2
    property real goalX: 0
    property real goalY: -2
    property bool started: false
    property var near: []
    property var pointed: null
    property bool dirty: true
    // How loud each song id sounds now, from the engine (after strip and place).
    readonly property var heard: {
        var levels = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            levels[voices[i].id] = voices[i].heard
        }
        return levels
    }
    onHeardChanged: dirty = true

    readonly property string hearing: settings.dsp ? settings.dsp.hearing : "speakers"
    readonly property string hint: hearing !== "headphones" ? hearingHint
        : status.binaural === false ? binauralHint : ""

    function limit(v) { return Math.max(-halfM, Math.min(halfM, v)) }

    function walkTo(x, y) {
        goalX = limit(x)
        goalY = limit(y)
    }

    function step(dx, dy) {
        walkTo(meX + dx * keyStepM, meY + dy * keyStepM)
    }

    // The nearest songs, nearest first.
    function nearest() {
        var order = songs.map(function (s) { return { song: s, d: Math.hypot(s.x - meX, s.y - meY) } })
        order.sort(function (a, b) { return a.d - b.d })
        return order.slice(0, heardCount)
    }

    // The scene: the nearest songs at their place relative to the listener (facing +y).
    function sing() {
        if (!started) {
            return
        }
        near = nearest()
        var parts = near.map(function (n) {
            return {
                id: n.song.id, gain: 1, start: n.song.start,
                place: { x: n.song.x - meX, y: n.song.y - meY, z: 0 }
            }
        })
        app.scene(JSON.stringify(parts), fadeS)
        dirty = true
    }

    // Walks towards the goal at walking pace.
    function tick() {
        var dx = goalX - meX
        var dy = goalY - meY
        var d = Math.hypot(dx, dy)
        if (d < arriveM) {
            return
        }
        var run = Math.min(d, paceMs * tickMs / 1000)
        meX += dx / d * run
        meY += dy / d * run
        dirty = true
    }

    function begin() {
        if (started || songs.length === 0) {
            return
        }
        var acts = { wild: [-3, 8], sad: [-8, -3] }
        if (acts[act]) {
            meX = acts[act][0]
            meY = acts[act][1]
            goalX = meX
            goalY = meY
        }
        started = true
        sing()
    }

    onSongsChanged: begin()
    Component.onCompleted: {
        app.loadCatalog(catalogSize)
        begin()
    }

    Timer {
        interval: page.tickMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: {
            page.tick()
            if (page.dirty) {
                map.requestPaint()
                page.dirty = false
            }
        }
    }
    Timer {
        interval: page.sceneMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.sing()
    }

    Item {
        id: field
        anchors.fill: parent
        visible: page.songs.length > 0
        focus: true
        activeFocusOnTab: true
        Accessible.role: Accessible.Pane
        Accessible.name: page.t("Karte der Sammlung: Stimmung nach rechts, Energie nach oben. Pfeiltasten oder WASD gehen.",
                                "Map of the collection: mood to the right, energy up. Arrow keys or WASD walk.")

        Keys.onPressed: function (e) {
            var moves = {}
            moves[Qt.Key_W] = [0, 1]; moves[Qt.Key_Up] = [0, 1]
            moves[Qt.Key_S] = [0, -1]; moves[Qt.Key_Down] = [0, -1]
            moves[Qt.Key_A] = [-1, 0]; moves[Qt.Key_Left] = [-1, 0]
            moves[Qt.Key_D] = [1, 0]; moves[Qt.Key_Right] = [1, 0]
            if (!moves[e.key]) {
                return
            }
            page.step(moves[e.key][0], moves[e.key][1])
            e.accepted = true
        }

        // The map square, centred between the headphones line above and the info below.
        readonly property real pad: Kirigami.Units.gridUnit * 2.5
        readonly property real roomTop: Kirigami.Units.gridUnit * 3
        // Below the map: its axis word and the info box (own space, nothing overlaps it).
        readonly property real roomBottom: infoBox.height + Kirigami.Units.largeSpacing * 2 + Kirigami.Units.gridUnit * 1.5
        readonly property real titleMax: Kirigami.Units.gridUnit * 9
        readonly property real zoom: Math.max(1, Math.min(width - pad * 2, height - roomTop - roomBottom) / page.sizeM)
        readonly property real originX: (width - zoom * page.sizeM) / 2
        readonly property real originY: roomTop + (height - roomTop - roomBottom - zoom * page.sizeM) / 2

        function px(x) { return originX + (x + page.halfM) * zoom }
        function py(y) { return originY + (page.halfM - y) * zoom }

        Canvas {
            id: map
            anchors.fill: parent
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()

            onPaint: {
                var g = getContext("2d")
                g.reset()
                var ink = KanteStyle.textColor
                var accent = Kirigami.Theme.highlightColor
                var gridColor = Qt.alpha(ink, 0.12)
                var dim = Qt.alpha(ink, 0.45)
                var s = field.zoom
                var font = Kirigami.Theme.defaultFont.pixelSize > 0
                    ? Kirigami.Theme.defaultFont.pixelSize : Kirigami.Units.gridUnit * 0.6

                // Grid every 2 m.
                g.strokeStyle = gridColor
                g.lineWidth = 1
                g.beginPath()
                for (var v = -page.halfM; v <= page.halfM; v += 2) {
                    g.moveTo(field.px(v), field.py(-page.halfM))
                    g.lineTo(field.px(v), field.py(page.halfM))
                    g.moveTo(field.px(-page.halfM), field.py(v))
                    g.lineTo(field.px(page.halfM), field.py(v))
                }
                g.stroke()

                // Axis words at the ends.
                g.fillStyle = dim
                g.font = font + "px sans-serif"
                g.textAlign = "center"
                g.fillText(page.t("↑ Energie · wild", "↑ Energy · wild"), field.px(0), field.py(page.halfM) - font * 0.6)
                g.fillText(page.t("ruhig", "calm"), field.px(0), field.py(-page.halfM) + font * 1.6)
                g.save()
                g.translate(field.px(-page.halfM) - font * 0.8, field.py(0))
                g.rotate(-Math.PI / 2)
                g.fillText(page.t("traurig", "sad"), 0, 0)
                g.restore()
                g.save()
                g.translate(field.px(page.halfM) + font * 1.4, field.py(0))
                g.rotate(Math.PI / 2)
                g.fillText(page.t("Stimmung · hell →", "Mood · bright →"), 0, 0)
                g.restore()

                // What is in earshot: out to the farthest sounding song.
                var reach = 1
                var on = {}
                for (var n = 0; n < page.near.length; n++) {
                    on[page.near[n].song.id] = true
                    reach = Math.max(reach, page.near[n].d)
                }
                g.fillStyle = Qt.alpha(accent, 0.08)
                g.strokeStyle = Qt.alpha(accent, 0.5)
                g.beginPath()
                g.arc(field.px(page.meX), field.py(page.meY), reach * s, 0, Math.PI * 2)
                g.fill()
                g.stroke()

                // Songs: all as dots, the sounding ones larger and named.
                g.textAlign = "center"
                for (var i = 0; i < page.songs.length; i++) {
                    var song = page.songs[i]
                    var lit = on[song.id] === true
                    var level = page.heard[song.id] || 0
                    g.fillStyle = lit ? ink : dim
                    g.beginPath()
                    g.arc(field.px(song.x), field.py(song.y), lit ? 4 + level * 6 : 2.5, 0, Math.PI * 2)
                    g.fill()
                }

                // Titles of the sounding songs, nearest first. Each takes the first spot
                // that touches no other title, sounding dot or the listener: above, below, beside,
                // then further up or down. A title that moved away is tied to its dot.
                //
                //      Title B
                //   ·──┘          ● dot of B, its title pushed up off Title A
                //     Title A
                //     ● dot of A
                var lx = field.px(page.meX)
                var ly = field.py(page.meY)
                var taken = [{ x: lx - 10, y: ly - 14, w: 20, h: 24 }]
                // The sounding dots are obstacles too.
                for (var d = 0; d < page.near.length; d++) {
                    taken.push({ x: field.px(page.near[d].song.x) - 8, y: field.py(page.near[d].song.y) - 8, w: 16, h: 16 })
                }
                var boxH = font + 6
                var gap = 9
                g.textBaseline = "middle"
                for (var k = 0; k < page.near.length; k++) {
                    var named = page.near[k].song
                    var dx = field.px(named.x)
                    var dy = field.py(named.y)
                    var text = named.title
                    while (text.length > 1 && g.measureText(text).width > field.titleMax) {
                        text = text.slice(0, -2) + "…"
                    }
                    var boxW = g.measureText(text).width + 6
                    var spots = [[0, -1], [0, 1], [1, 0], [-1, 0]]
                    for (var step = 1; step <= 6; step++) {
                        spots.push([0, -1 - step], [0, 1 + step])
                    }
                    for (var c = 0; c < spots.length; c++) {
                        var cx = dx + spots[c][0] * (boxW / 2 + gap)
                        var rows = spots[c][1]
                        var cy = dy + (rows === 0 ? 0 : Math.sign(rows) * (boxH / 2 + gap + (Math.abs(rows) - 1) * boxH))
                        // Inside the map, so the axis words stay clear.
                        cx = Math.max(field.px(-page.halfM) + boxW / 2, Math.min(field.px(page.halfM) - boxW / 2, cx))
                        cy = Math.max(field.py(page.halfM) + boxH / 2, Math.min(field.py(-page.halfM) - boxH / 2, cy))
                        var box = { x: cx - boxW / 2, y: cy - boxH / 2, w: boxW, h: boxH }
                        var clash = taken.some(function (o) {
                            return box.x < o.x + o.w && o.x < box.x + box.w && box.y < o.y + o.h && o.y < box.y + box.h
                        })
                        if (clash && c < spots.length - 1) {
                            continue
                        }
                        taken.push(box)
                        if (c >= 4) {
                            g.strokeStyle = dim
                            g.beginPath()
                            g.moveTo(dx, dy)
                            g.lineTo(cx, cy + (cy < dy ? boxH / 2 : -boxH / 2))
                            g.stroke()
                        }
                        g.fillStyle = ink
                        g.fillText(text, cx, cy)
                        break
                    }
                }
                g.textBaseline = "alphabetic"

                // The walk: a dashed line to the goal, the listener (facing north) on top.
                g.strokeStyle = accent
                g.setLineDash([3, 4])
                g.beginPath()
                g.moveTo(field.px(page.meX), field.py(page.meY))
                g.lineTo(field.px(page.goalX), field.py(page.goalY))
                g.stroke()
                g.setLineDash([])
                g.beginPath()
                g.arc(field.px(page.goalX), field.py(page.goalY), 5, 0, Math.PI * 2)
                g.stroke()
                var mx = field.px(page.meX)
                var my = field.py(page.meY)
                g.fillStyle = accent
                g.beginPath()
                g.moveTo(mx, my - 11)
                g.lineTo(mx + 7, my + 7)
                g.lineTo(mx - 7, my + 7)
                g.closePath()
                g.fill()
            }
        }

        // The song under the pointer, for the tooltip.
        function songAt(x, y) {
            var best = null
            var bestD = page.hoverReach
            for (var i = 0; i < page.songs.length; i++) {
                var d = Math.hypot(px(page.songs[i].x) - x, py(page.songs[i].y) - y)
                if (d < bestD) {
                    best = page.songs[i]
                    bestD = d
                }
            }
            return best
        }

        // Tap to walk there, drag to steer.
        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.CrossCursor
            function steer(m) {
                page.walkTo((m.x - field.originX) / field.zoom - page.halfM,
                            page.halfM - (m.y - field.originY) / field.zoom)
            }
            onPressed: function (m) {
                field.forceActiveFocus()
                steer(m)
            }
            onPositionChanged: function (m) {
                if (pressed) {
                    steer(m)
                }
                page.pointed = field.songAt(m.x, m.y)
            }
            onExited: page.pointed = null
        }

        KanteHoverTip {
            target: touch
            text: page.pointed && !touch.pressed ? page.pointed.title + " · " + page.pointed.artist : ""
        }

        // The headphones line: what the person misses on speakers.
        QQC2.Label {
            visible: page.hint !== ""
            anchors { top: parent.top; left: parent.left; right: parent.right; margins: Kirigami.Units.largeSpacing }
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: page.hint
            color: KanteStyle.textColor
            opacity: KanteStyle.dimOpacity
        }

        // The nearest song.
        Rectangle {
            id: infoBox
            anchors { left: parent.left; bottom: parent.bottom; margins: Kirigami.Units.largeSpacing }
            width: Math.min(field.width - Kirigami.Units.largeSpacing * 2, Kirigami.Units.gridUnit * 34)
            height: info.implicitHeight + Kirigami.Units.largeSpacing * 2
            color: KanteStyle.backgroundColor
            border.color: Qt.alpha(KanteStyle.textColor, 0.4)

            ColumnLayout {
                id: info
                anchors { fill: parent; margins: Kirigami.Units.largeSpacing }
                spacing: Kirigami.Units.smallSpacing

                QQC2.Label {
                    Layout.fillWidth: true
                    readonly property var first: page.near.length > 0 ? page.near[0].song : null
                    text: first ? page.t("Am nächsten: ", "Nearest: ") + first.title + " · " + first.artist
                        : page.t("Tippe auf die Karte", "Tap the map")
                    color: KanteStyle.textColor
                    font.bold: true
                    elide: Text.ElideRight
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.t("Tippen oder ziehen zum Gehen, Pfeiltasten oder WASD Schritt für Schritt.",
                                 "Tap or drag to walk, arrow keys or WASD step by step.")
                    color: KanteStyle.textColor
                    opacity: KanteStyle.dimOpacity
                    wrapMode: Text.WordWrap
                }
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
                : page.t("Keine Karte", "No map")
            text: page.app.busy !== "" ? ""
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Stimmung noch Energie.",
                             "AudioMuse-AI is missing: without analysis klang knows neither mood nor energy.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
