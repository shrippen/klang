import QtQuick
import QtQuick.Shapes
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Lauschen: at a party you do not hear one song, you hear whom you turn to. Six songs that
// sound alike play at once in a circle around the listener, seen here from above:
//
//            song 0
//        song 5   song 1       the head (nose = gaze) stands in the middle;
//           (head)             the song in front is loud, the rest stays room
//        song 4   song 2
//            song 3
//
//   level  1 ┤        ╱╲        gain = bg + (1 - bg) x cos(off)^2 (bg = backgroundLevel),
//            │      ╱    ╲      off = angle between gaze and song (0 at pi/2 and beyond)
//   bg       ┤____╱        ╲____
//            └──────┬───────────▶ off
//                   0
//
// Turning (drag sideways, arrow keys) turns the room round the head; stepping towards the
// song in front (double click, Enter) brings it closer, and back again. "New circle" makes
// the song in front the middle of six new ones: listening becomes walking from circle to
// circle. Every song's place is sent to the engine as a scene (app.scene) a few times a
// second, relative to the head (facing +y): x = d sin(off), y = d cos(off).
//
// Screenshot hook (demo build only): --act turn | near turns to the third song, resp. turns
// to the second and steps towards it.
ModePage {
    id: page

    title: t("Lauschen", "Listening in")
    thought: t(
        "Auf einer Feier hört man nicht ein Lied, man hört, wem man sich zuwendet. Sechs verwandte Stücke spielen gleichzeitig im Kreis um dich. Wohin du den Kopf drehst, das wird deutlich; der Rest bleibt Raum. Auswählen heißt hier: sich umdrehen.",
        "At a party you do not hear one song, you hear whom you turn to. Six related songs play at once in a circle around you. Whatever you turn your head to becomes clear; the rest stays room. To choose means to turn round.")
    needs: t(
        "Sechs Quellen mit Ort in einer Szene; Energie und Stimmung je Stück aus AudioMuse, um die Nachbarn eines Stücks zu finden.",
        "Six sources with a place in one scene; energy and mood per song from AudioMuse, to find a song's neighbours.")

    // The circle: how many songs, how far from the head (m).
    readonly property int circleSize: 6
    readonly property real radiusM: 2.4
    // Share of the way to the song in front that one step covers.
    readonly property real stepShare: 0.55
    // Beyond this angle (rad) from the gaze no song counts as "in front".
    readonly property real focusRad: 1.0
    // Level of a song the person is not turned to.
    readonly property real backgroundLevel: 0.35
    // Gaze moved by one key press, by one pixel of dragging (rad).
    readonly property real keyTurn: 0.2
    readonly property real dragTurn: 0.008
    // The scene is sent this often; the engine glides over `glideS` between.
    readonly property int sendMs: 150
    readonly property real glideS: 0.25
    readonly property int walkMs: 450
    // A song starts between these shares of its length: the middle, not the intro.
    readonly property real startFrom: 0.2
    readonly property real startSpan: 0.5
    // Songs visited, kept so that a new circle brings new songs.
    readonly property int trailKept: 30
    // Room around the circle (m) for the titles; the scale fits the room to the window.
    readonly property real edgeM: 1.1
    // The gaze cone: how far it reaches (x circle radius), how strong at the head, how many
    // slices make its soft sides.
    readonly property real coneReach: 1.4
    readonly property real coneAlpha: 0.4
    readonly property int coneSlices: 36

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []
    readonly property bool headphones: settings.dsp ? settings.dsp.hearing === "headphones" : false

    // The circle: [{song, x, y (room, m), start (s)}], the head's gaze (rad, 0 = first song),
    // its place in the room (m) and whether it has stepped towards a song.
    property var spots: []
    property var trail: []
    property real facing: 0
    property real meX: 0
    property real meY: 0
    property bool walked: false
    property string lastSent: ""

    Behavior on meX { NumberAnimation { duration: page.walkMs; easing.type: Easing.InOutQuad } }
    Behavior on meY { NumberAnimation { duration: page.walkMs; easing.type: Easing.InOutQuad } }

    // Per song, seen from the head: angle off the gaze (-pi..pi), distance, level, and the
    // place relative to the head. Arguments only so that the bindings follow them.
    function look(spots, facing, meX, meY) {
        return spots.map(function (s) {
            var dx = s.x - meX
            var dy = s.y - meY
            var d = Math.hypot(dx, dy)
            var off = Math.atan2(Math.sin(Math.atan2(dx, dy) - facing), Math.cos(Math.atan2(dx, dy) - facing))
            var w = Math.cos(Math.min(Math.abs(off), Math.PI / 2))
            return {
                song: s.song,
                start: s.start,
                off: off,
                dist: d,
                gain: backgroundLevel + (1 - backgroundLevel) * w * w,
                x: d * Math.sin(off),
                y: d * Math.cos(off)
            }
        })
    }

    readonly property var view: look(spots, facing, meX, meY)

    // The song most in front, if one is within `focusRad` of the gaze.
    readonly property int frontIndex: {
        var best = -1
        var bestOff = focusRad
        for (var i = 0; i < view.length; i++) {
            if (Math.abs(view[i].off) < bestOff) {
                best = i
                bestOff = Math.abs(view[i].off)
            }
        }
        return best
    }
    readonly property var front: frontIndex >= 0 ? view[frontIndex].song : null

    // How loud each song id sounds now, from the engine (after strip and place).
    readonly property var heard: {
        var levels = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            levels[voices[i].id] = voices[i].heard
        }
        return levels
    }

    readonly property string hearingNote: {
        if (!headphones) {
            return t("Mit Kopfhörern hörst du auch hinten und oben: Einstellungen, „Hören über“.",
                     "With headphones you also hear behind and above: settings, “Listen on”.")
        }
        if (status.binaural === false) {
            return t("Kopfhörer gewählt, aber dieses Ausgabegerät kann nicht binaural (Einstellungen, „Hören über“): Orte kommen über die Lautsprecher.",
                     "Headphones chosen, but this output device cannot do binaural (settings, “Listen on”): places come through the speakers.")
        }
        return ""
    }

    // A circle of `seed` and its nearest songs by mood (valence x energy), none of the
    // songs in `avoid`. The seed sits at angle 0, the rest evenly round.
    function circleOf(seed, avoid) {
        var skip = avoid.concat([seed.id])
        var picked = [seed]
        while (picked.length < circleSize) {
            var id = app.nearest(seed.valence, seed.energy, JSON.stringify(skip))
            var song = id === "" ? null : songs.find(function (s) { return s.id === id })
            if (!song) {
                break
            }
            skip.push(id)
            picked.push(song)
        }
        return picked.map(function (song, i) {
            var a = i / picked.length * Math.PI * 2
            return {
                song: song,
                x: Math.sin(a) * radiusM,
                y: Math.cos(a) * radiusM,
                start: (song.duration || 0) * (startFrom + Math.random() * startSpan)
            }
        })
    }

    function enter(seed, avoid) {
        spots = circleOf(seed, avoid)
        trail = trail.concat(spots.map(function (s) { return s.song.id })).slice(-trailKept)
        facing = 0
        walked = false
        meX = 0
        meY = 0
        send()
    }

    // The first circle: round the song playing now if the catalog has it, else a random one.
    function begin() {
        if (spots.length > 0 || songs.length === 0) {
            return
        }
        var playing = song ? songs.find(function (s) { return s.id === song.id }) : null
        enter(playing || songs[Math.floor(Math.random() * songs.length)], [])
        if (act === "turn" && spots.length > 2) {
            facing = Math.atan2(spots[2].x, spots[2].y)
        }
        if (act === "near" && spots.length > 1) {
            facing = Math.atan2(spots[1].x, spots[1].y)
            step()
        }
    }

    // A new circle round the song in front, not repeating what was heard lately.
    function renew() {
        if (!front) {
            return
        }
        var avoid = trail.filter(function (id) { return id !== front.id })
        enter(front, avoid)
    }

    // Towards the song in front, or back to the middle when already stepped forward.
    function step() {
        if (walked) {
            walked = false
            meX = 0
            meY = 0
            return
        }
        if (frontIndex < 0) {
            return
        }
        var s = spots[frontIndex]
        walked = true
        meX = s.x * stepShare
        meY = s.y * stepShare
    }

    function turn(by) { facing += by }

    // The scene: every song at its place round the head, at its level.
    function send() {
        if (view.length === 0) {
            return
        }
        var parts = view.map(function (v) {
            return { id: v.song.id, gain: v.gain, start: v.start, place: { x: v.x, y: v.y, z: 0 } }
        })
        var json = JSON.stringify(parts)
        if (json === lastSent) {
            return
        }
        lastSent = json
        app.scene(json, glideS)
    }

    onSongsChanged: begin()
    Component.onCompleted: {
        app.loadCatalog(300)
        begin()
    }

    Timer {
        interval: page.sendMs
        running: !page.paused
        repeat: true
        onTriggered: page.send()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.spots.length > 0

        // The hearing line has a row of its own above the drawing.
        Rectangle {
            Layout.fillWidth: true
            visible: page.hearingNote !== ""
            implicitHeight: note.implicitHeight + Kirigami.Units.largeSpacing
            color: KanteStyle.backgroundColor
            QQC2.Label {
                id: note
                anchors { fill: parent; leftMargin: Kirigami.Units.largeSpacing; rightMargin: Kirigami.Units.largeSpacing; topMargin: Kirigami.Units.smallSpacing; bottomMargin: Kirigami.Units.smallSpacing }
                text: page.hearingNote
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
            }
        }

        // The room, from above: the rug, the cone of the gaze, the songs, the head.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true

            readonly property color ink: KanteStyle.stageTextColor
            readonly property color lamp: KanteStyle.stageLabelColor("yellow")
            // Pixels per metre, and the room's middle in pixels.
            readonly property real scale: Math.min(width, height) / 2 / (page.radiusM + page.edgeM)
            readonly property real cx: width / 2
            readonly property real cy: height / 2

            function px(x) { return cx + x * scale }
            function py(y) { return cy - y * scale }

            Item {
                id: room
                anchors.fill: parent
                focus: true
                activeFocusOnTab: true
                Accessible.role: Accessible.Slider
                Accessible.name: page.t("Salon von oben; ziehen oder Pfeiltasten drehen den Kopf, Doppelklick oder Eingabe geht auf das Stück vor dir zu",
                                        "Room from above; drag or arrow keys turn the head, double click or Enter steps towards the song in front")
                Accessible.description: page.front ? page.front.title + ", " + page.front.artist : ""

                Keys.onLeftPressed: page.turn(-page.keyTurn)
                Keys.onRightPressed: page.turn(page.keyTurn)
                Keys.onReturnPressed: page.step()
                Keys.onEnterPressed: page.step()
                Keys.onEscapePressed: if (page.walked) { page.step() }

                DragHandler {
                    target: null
                    xAxis.enabled: true
                    yAxis.enabled: false
                    property real last: 0
                    onActiveChanged: last = 0
                    onTranslationChanged: {
                        page.turn((translation.x - last) * page.dragTurn)
                        last = translation.x
                    }
                }
                TapHandler {
                    onTapped: room.forceActiveFocus()
                    onDoubleTapped: page.step()
                }

                // The rug, with its radius written on it.
                Rectangle {
                    x: stage.px(0) - width / 2
                    y: stage.py(0) - height / 2
                    width: (page.radiusM * stage.scale + KanteStyle.unit(40)) * 2
                    height: width
                    radius: width / 2
                    color: KanteStyle.tint(stage.ink, 0.06)
                    border.color: KanteStyle.tint(stage.ink, 0.25)
                    border.width: KanteStyle.lineWidth
                }
                Rectangle {
                    x: stage.px(0) - width / 2
                    y: stage.py(0) - height / 2
                    width: page.radiusM * stage.scale * 2
                    height: width
                    radius: width / 2
                    color: "transparent"
                    border.color: KanteStyle.tint(stage.ink, 0.18)
                    border.width: KanteStyle.lineWidth
                }

                // The cone of the gaze: a wedge of light as wide as "in front" reaches. It
                // fades with distance and, slice by slice, towards its sides (the same
                // cos^2 as the level), so no edge shows.
                KanteCanvas {
                    anchors.fill: parent
                    repaintOn: [page.facing, page.meX, page.meY, stage.scale, width, height]
                    onPaint: {
                        var c = getContext("2d")
                        c.clearRect(0, 0, width, height)
                        var hx = stage.px(page.meX)
                        var hy = stage.py(page.meY)
                        var reach = page.radiusM * stage.scale * page.coneReach
                        var grad = c.createRadialGradient(hx, hy, 0, hx, hy, reach)
                        grad.addColorStop(0, Qt.alpha(stage.lamp, page.coneAlpha))
                        grad.addColorStop(1, Qt.alpha(stage.lamp, 0))
                        c.fillStyle = grad
                        // Canvas angles run clockwise from +x; the gaze at 0 points up.
                        var centre = page.facing - Math.PI / 2
                        var slice = 2 * page.focusRad / page.coneSlices
                        for (var i = 0; i < page.coneSlices; i++) {
                            var from = -page.focusRad + i * slice
                            var mid = from + slice / 2
                            var w = Math.cos(mid / page.focusRad * Math.PI / 2)
                            c.globalAlpha = w * w
                            c.beginPath()
                            c.moveTo(hx, hy)
                            c.arc(hx, hy, reach, centre + from, centre + from + slice)
                            c.closePath()
                            c.fill()
                        }
                    }
                }

                // The songs: bigger when louder, the one in front lit and written bold.
                Repeater {
                    model: page.spots
                    delegate: Item {
                        id: spot
                        required property var modelData
                        required property int index
                        readonly property var place: modelData
                        readonly property bool lit: index === page.frontIndex
                        readonly property real labelDim: 0.75
                        readonly property real level: page.heard[modelData.song.id] || 0
                        readonly property real size: KanteStyle.unit(18) + (lit ? KanteStyle.unit(10) : 0) + level * KanteStyle.unit(24)

                        x: place ? stage.px(place.x) : 0
                        y: place ? stage.py(place.y) : 0

                        Rectangle {
                            x: -width / 2
                            y: -height / 2
                            width: spot.size
                            height: width
                            radius: width / 2
                            color: spot.lit ? stage.lamp : Qt.alpha(stage.ink, 0.45)
                            border.color: stage.ink
                            border.width: spot.lit ? KanteStyle.lineWidth * 2 : 0
                            Behavior on width { NumberAnimation { duration: 120 } }
                        }
                        QQC2.Label {
                            // Above the dot in the upper half of the room, below in the lower.
                            x: -width / 2
                            y: spot.place && spot.place.y > 0 ? -height - spot.size / 2 - KanteStyle.unit(4) : spot.size / 2 + KanteStyle.unit(4)
                            width: Kirigami.Units.gridUnit * 8
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                            text: spot.modelData.song.title
                            color: stage.ink
                            opacity: spot.lit ? 1 : labelDim
                            font.bold: spot.lit
                        }
                        HoverHandler { id: hover }
                        QQC2.ToolTip.visible: hover.hovered
                        QQC2.ToolTip.text: spot.modelData.song.title + " · " + spot.modelData.song.artist
                    }
                }

                // The head with its nose, where the person stands.
                Item {
                    x: stage.px(page.meX)
                    y: stage.py(page.meY)
                    rotation: page.facing * 180 / Math.PI
                    Rectangle {
                        x: -width / 2
                        y: -height / 2
                        width: KanteStyle.unit(22)
                        height: width
                        radius: width / 2
                        color: stage.ink
                    }
                    Shape {
                        ShapePath {
                            fillColor: stage.ink
                            strokeWidth: 0
                            startX: -KanteStyle.unit(6)
                            startY: -KanteStyle.unit(9)
                            PathLine { x: 0; y: -KanteStyle.unit(20) }
                            PathLine { x: KanteStyle.unit(6); y: -KanteStyle.unit(9) }
                        }
                    }
                }
            }

            // The radius of the circle, written at its edge.
            QQC2.Label {
                x: stage.px(0) + page.radiusM * stage.scale + KanteStyle.unit(6)
                y: stage.py(0) - height / 2
                text: page.radiusM.toLocaleString(Qt.locale(), "f", 1) + " m"
                color: stage.ink
                opacity: KanteStyle.dimOpacity
                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                visible: stage.px(0) + page.radiusM * stage.scale + width + KanteStyle.unit(6) < stage.width
            }
        }

        // What is in front, and what can be done.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                Layout.fillWidth: true
                text: page.front ? page.front.title : page.t("Zwischen zwei Gesprächen", "Between two conversations")
                elide: Text.ElideRight
                color: KanteStyle.textColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.6)
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: page.front
                    ? page.front.artist + " · " + page.t("vor dir", "in front")
                    : page.t("Zieh oder drück ← →, bis ein Stück vor dir ist.", "Drag or press ← → until a song is in front of you.")
                elide: Text.ElideRight
                color: KanteStyle.mutedTextColor
            }
            Flow {
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing

                KanteButton {
                    text: page.walked ? page.t("Zurück", "Step back") : page.t("Hingehen", "Step closer")
                    enabled: page.walked || page.front !== null
                    onClicked: {
                        page.step()
                        room.forceActiveFocus()
                    }
                    Accessible.name: text
                }
                KanteButton {
                    text: page.t("Neuer Kreis", "New circle")
                    enabled: page.front !== null
                    onClicked: {
                        page.renew()
                        room.forceActiveFocus()
                    }
                    Accessible.name: page.t("Neuer Kreis um das Stück vor dir", "New circle round the song in front")
                }
                QQC2.Label {
                    text: page.t("Ziehen oder ← → drehen den Kopf · Doppelklick oder Eingabe: hingehen",
                                 "Drag or ← → turn the head · double click or Enter: step closer")
                    color: KanteStyle.mutedTextColor
                    font: Kirigami.Theme.smallFont
                }
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: stage.lamp, text: page.t("Vor dir: laut", "In front: loud") },
                    { color: Qt.alpha(KanteStyle.textColor, 0.45), text: page.t("Im Raum: leise, ein Punkt je Stück", "In the room: quiet, one dot per song") },
                    { color: KanteStyle.textColor, marker: "ring", text: page.t("Du, die Nase zeigt den Blick", "You, the nose shows your gaze") }
                ]
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.spots.length === 0
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: page.app.busy !== "" ? page.t("Lade die Sammlung", "Loading the library")
                : page.t("Kein Kreis", "No circle")
            text: page.app.busy !== "" ? ""
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Stimmung noch Energie.",
                             "AudioMuse-AI is missing: without analysis klang knows neither mood nor energy.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
