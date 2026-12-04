import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Dirigent: six songs of similar tempo sit in a half circle in front of the listener like
// an orchestra, seen from above:
//
//        seat 1  seat 2  seat 3  seat 4 ...      4 m away, from -70 to +70 degrees
//           ╲      │      │      ╱                (x = 4 sin a, y = 4 cos a)
//             ╲    │      │    ╱
//                  baton ╱                       the baton points at a seat (angle) and
//                                                height sets its level: high = loud
//
// Pointing (drag, or Left/Right to choose) picks a seat; the hand's height (pointer up or
// down, or Up/Down) sets that song's level, which glides. The songs come from the catalog by
// tempo (`byTempo` round the playing song), so they sit together rhythmically. The speed of
// the stroke gives a conducted tempo, shown as a beat indicator only: the player has no
// playback speed per song, so the songs keep their own tempo.
//
// Screenshot hook (demo build only, window.arg): --act baton  sets levels and a seat.
ModePage {
    id: page

    title: t("Dirigent", "Conductor")
    thought: t(
        "Sechs Stücke gleichen Tempos sitzen im Halbkreis vor dir wie ein Orchester. Du zeigst mit dem Taktstock auf eines, hebst oder senkst die Hand, und es wird lauter oder leiser. Mischen heißt hier: dirigieren.",
        "Six songs of the same tempo sit in a half circle in front of you like an orchestra. You point the baton at one, raise or lower your hand, and it gets louder or quieter. To mix means to conduct.")
    needs: t(
        "Sechs Quellen an festen Orten in einer Szene, Pegel je Quelle gleitend; Tempo je Stück aus AudioMuse. Ein Tempo je Stück gibt es im Player noch nicht: der Strich zeigt den Takt nur an, die Stücke behalten ihr eigenes.",
        "Six sources at fixed places in one scene, each level gliding; tempo per song from AudioMuse. The player has no playback speed per song yet: the stroke only shows a beat, the songs keep their own tempo.")

    readonly property int seatCount: 6
    // The half circle: from -spanDeg to +spanDeg, the seats' distance (m).
    readonly property real spanDeg: 70
    readonly property real distanceM: 4
    readonly property real startLevel: 0.5
    // The scene's gain at level 1; six songs at once need room.
    readonly property real maxGain: 0.8
    readonly property real keyStep: 0.1
    // The baton points at a seat if its angle is within this of the seat (rad).
    readonly property real pointRad: 0.25
    // Share of the stage's height, from the top, where level 1 sits and how far level 0 is below.
    readonly property real topShare: 0.15
    readonly property real spanShare: 0.7
    // The scene is sent this often; the engine glides over `glideS` between.
    readonly property int sendMs: 150
    readonly property real glideS: 0.3
    // A song starts between these shares of its length: the middle, not the intro.
    readonly property real startFrom: 0.2
    readonly property real startSpan: 0.5
    // Conducted tempo: factor from the stroke's speed (px/ms), its limits and its smoothing.
    readonly property int tempoMs: 50
    readonly property real tempoBase: 0.8
    readonly property real tempoPerSpeed: 0.6
    readonly property real tempoMax: 1.3
    readonly property real tempoSmooth: 0.1
    // Trail: how long a point lives (s), how often it ages, how many are kept.
    readonly property real trailLife: 0.4
    readonly property int trailMs: 33
    readonly property int trailMax: 60
    // Levels as they reach the ear are small; lifted to a ring's range.
    readonly property real loudGain: 4
    readonly property int flashMaxMs: 300
    readonly property real flashShare: 0.6
    readonly property int msPerMinute: 60000

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []
    readonly property bool headphones: settings.dsp ? settings.dsp.hearing === "headphones" : false

    // The seats: [{song, x, y (m), angle (rad), start (s)}], their levels, the chosen seat.
    property var seats: []
    property var levels: []
    property int chosen: -1
    property real refBpm: 0
    property real tempoRate: 1
    property real moved: 0
    property bool batonDown: false
    property var trail: []
    property string lastSent: ""

    readonly property real conductedBpm: refBpm * tempoRate

    // How loud each song id sounds now, from the engine (after strip and place).
    readonly property var heard: {
        var result = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            result[voices[i].id] = voices[i].heard
        }
        return result
    }

    readonly property string hearingNote: {
        if (!headphones) {
            return t("Mit Kopfhörern hörst du die Stücke im Halbkreis vor dir verteilt: Einstellungen, „Hören über“.",
                     "With headphones you hear the songs spread out in a half circle in front of you: settings, “Listen on”.")
        }
        if (status.binaural === false) {
            return t("Kopfhörer gewählt, aber dieses Ausgabegerät kann nicht binaural (Einstellungen, „Hören über“): Orte kommen über die Lautsprecher.",
                     "Headphones chosen, but this output device cannot do binaural (settings, “Listen on”): places come through the speakers.")
        }
        return ""
    }

    function clamp(v, low, high) { return Math.max(low, Math.min(high, v)) }

    // Six songs near the tempo of the one playing if the catalog (a random sample of the
    // library) holds it, else of one at random: each next is the catalog's nearest in tempo
    // that is not yet taken.
    function pick() {
        var timed = songs.filter(function (s) { return s.bpm > 0 })
        if (timed.length === 0) {
            return []
        }
        var playing = song ? timed.find(function (s) { return s.id === song.id }) : null
        var seed = playing || timed[Math.floor(Math.random() * timed.length)]
        var skip = [seed.id]
        var picked = [seed]
        while (picked.length < seatCount) {
            var id = app.byTempo(seed.bpm, JSON.stringify(skip))
            var next = id === "" ? null : timed.find(function (s) { return s.id === id })
            if (!next) {
                break
            }
            skip.push(id)
            picked.push(next)
        }
        refBpm = seed.bpm
        return picked
    }

    function begin() {
        if (seats.length > 0 || songs.length === 0) {
            return
        }
        var picked = pick()
        if (picked.length === 0) {
            return
        }
        // Slow songs on the left, quick on the right, so the tempo reads like a scale.
        picked.sort(function (a, b) { return a.bpm - b.bpm })
        var count = picked.length
        seats = picked.map(function (s, i) {
            var a = (count === 1 ? 0 : (-spanDeg + i * 2 * spanDeg / (count - 1))) * Math.PI / 180
            return {
                song: s,
                angle: a,
                x: Math.sin(a) * distanceM,
                y: Math.cos(a) * distanceM,
                start: (s.duration || 0) * (startFrom + Math.random() * startSpan)
            }
        })
        levels = seats.map(function () { return startLevel })
        applyAct()
        send()
        // The room shows only now that there are seats; a hidden item takes no focus.
        Qt.callLater(function () { room.forceActiveFocus() })
    }

    function applyAct() {
        if (act !== "baton") {
            return
        }
        var sample = [0.9, 0.5, 0.7, 0.3, 0.6, 0.2]
        levels = seats.map(function (s, i) { return sample[i % sample.length] })
        chosen = Math.min(2, seats.length - 1)
        tempoRate = 1.12
    }

    function setLevel(index, level) {
        if (index < 0 || index >= levels.length) {
            return
        }
        var next = levels.slice()
        next[index] = clamp(level, 0, 1)
        // The send timer passes it on; sending on every pointer event would restart the glide.
        levels = next
    }

    function choose(step) {
        if (seats.length === 0) {
            return
        }
        chosen = chosen < 0 ? (step > 0 ? 0 : seats.length - 1) : clamp(chosen + step, 0, seats.length - 1)
    }

    function raise(by) {
        if (chosen >= 0) {
            setLevel(chosen, levels[chosen] + by)
        }
    }

    // The scene: every song at its seat, at its level.
    function send() {
        if (seats.length === 0) {
            return
        }
        var parts = seats.map(function (s, i) {
            return { id: s.song.id, gain: levels[i] * maxGain, start: s.start, place: { x: s.x, y: s.y, z: 0 } }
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
        room.forceActiveFocus()
    }

    Timer {
        interval: page.sendMs
        running: !page.paused && page.seats.length > 0
        repeat: true
        onTriggered: page.send()
    }

    // The conducted tempo follows the stroke's speed; at rest it returns to the song's own.
    Timer {
        interval: page.tempoMs
        running: page.seats.length > 0
        repeat: true
        onTriggered: {
            var target = 1
            if (page.batonDown) {
                target = page.clamp(page.tempoBase + page.moved / page.tempoMs * page.tempoPerSpeed, page.tempoBase, page.tempoMax)
            }
            page.moved = 0
            page.tempoRate += (target - page.tempoRate) * page.tempoSmooth
        }
    }

    // The trail's points age and go.
    Timer {
        interval: page.trailMs
        running: page.trail.length > 0
        repeat: true
        onTriggered: {
            var step = page.trailMs / 1000 / page.trailLife
            page.trail = page.trail
                .map(function (p) { return { x: p.x, y: p.y, life: p.life - step } })
                .filter(function (p) { return p.life > 0 })
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.seats.length > 0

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

        // The orchestra from above: the seats in a half circle, the baton's trail.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true

            readonly property color ink: KanteStyle.stageTextColor
            readonly property color lamp: KanteStyle.stageLabelColor("yellow")
            readonly property color tone: KanteStyle.stageLabelColor("blue")
            readonly property real baseY: height - KanteStyle.unit(44)
            readonly property real reach: Math.max(KanteStyle.unit(80), Math.min(width * 0.42, (baseY - KanteStyle.unit(60)) / 0.9))

            function seatX(s) { return width / 2 + Math.sin(s.angle) * reach * 0.95 }
            function seatY(s) { return baseY - Math.cos(s.angle) * reach * 0.9 }

            // The conductor's reach: a half circle where the seats sit.
            Rectangle {
                x: stage.width / 2 - width / 2
                y: stage.baseY - height / 2
                width: stage.reach * 1.9
                height: width
                radius: width / 2
                color: "transparent"
                border.color: KanteStyle.tint(stage.ink, 0.18)
                border.width: KanteStyle.lineWidth
            }

            Item {
                id: room
                anchors.fill: parent
                activeFocusOnTab: true
                Accessible.role: Accessible.Slider
                Accessible.name: page.t("Orchester von oben; Pfeil links und rechts wählt ein Stück, hoch und runter stellt seine Lautstärke; mit der Maus ziehen zeigt und regelt",
                                        "Orchestra from above; arrow left and right choose a song, up and down set its level; drag with the mouse to point and set")
                Accessible.description: page.chosen >= 0 ? page.seats[page.chosen].song.title + ", " + Math.round(page.levels[page.chosen] * 100) + " %" : ""

                Keys.onLeftPressed: page.choose(-1)
                Keys.onRightPressed: page.choose(1)
                Keys.onUpPressed: page.raise(page.keyStep)
                Keys.onDownPressed: page.raise(-page.keyStep)

                // The baton's trail, newest brightest.
                KanteCanvas {
                    anchors.fill: parent
                    repaintOn: [page.trail, width, height]
                    onPaint: {
                        var c = getContext("2d")
                        c.clearRect(0, 0, width, height)
                        c.lineCap = "round"
                        c.strokeStyle = stage.ink
                        for (var i = 1; i < page.trail.length; i++) {
                            var p = page.trail[i]
                            c.globalAlpha = p.life
                            c.lineWidth = KanteStyle.unit(4) * p.life
                            c.beginPath()
                            c.moveTo(page.trail[i - 1].x, page.trail[i - 1].y)
                            c.lineTo(p.x, p.y)
                            c.stroke()
                        }
                        c.globalAlpha = 1
                    }
                }

                Repeater {
                    model: page.seats
                    delegate: Item {
                        id: seat
                        required property var modelData
                        required property int index
                        readonly property bool on: index === page.chosen
                        readonly property real level: page.levels[index] !== undefined ? page.levels[index] : 0
                        readonly property real sounding: Math.min(1, (page.heard[modelData.song.id] || 0) * page.loudGain)
                        readonly property real size: KanteStyle.unit(18) + level * KanteStyle.unit(22)

                        x: stage.seatX(modelData)
                        y: stage.seatY(modelData)

                        // The level: the disc's size and fill.
                        Rectangle {
                            x: -width / 2
                            y: -height / 2
                            width: seat.size * 2
                            height: width
                            radius: width / 2
                            color: stage.tone
                            opacity: 0.15 + seat.level * 0.7
                            Behavior on width { NumberAnimation { duration: 120 } }
                        }
                        // What the engine lets through: a ring that breathes with the song.
                        Rectangle {
                            x: -width / 2
                            y: -height / 2
                            width: seat.size * 2 * (0.6 + seat.sounding * 0.4)
                            height: width
                            radius: width / 2
                            color: "transparent"
                            border.color: stage.lamp
                            border.width: KanteStyle.lineWidth * 2
                            opacity: seat.sounding
                        }
                        Rectangle {
                            x: -width / 2
                            y: -height / 2
                            width: seat.size * 2
                            height: width
                            radius: width / 2
                            color: "transparent"
                            border.color: seat.on ? stage.ink : KanteStyle.mutedTextColor
                            border.width: seat.on ? KanteStyle.lineWidth * 3 : KanteStyle.lineWidth
                        }
                        Column {
                            x: -width / 2
                            y: seat.size + KanteStyle.unit(8)
                            width: Math.min(KanteStyle.unit(130), stage.reach * 0.6)
                            QQC2.Label {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                elide: Text.ElideRight
                                text: seat.modelData.song.title
                                color: stage.ink
                                font.bold: seat.on
                            }
                            QQC2.Label {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                elide: Text.ElideRight
                                text: Math.round(seat.level * 100) + " % · " + Math.round(seat.modelData.song.bpm) + " bpm"
                                color: stage.ink
                                opacity: KanteStyle.dimOpacity
                                font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                            }
                        }
                    }
                }

                // Pointing and raising: the angle from the podium picks the seat, the height sets its level.
                MouseArea {
                    anchors.fill: parent
                    property real lastX: 0
                    property real lastY: 0

                    function aim(mx, my) {
                        page.moved += Math.hypot(mx - lastX, my - lastY)
                        lastX = mx
                        lastY = my
                        page.trail = page.trail.concat([{ x: mx, y: my, life: 1 }]).slice(-page.trailMax)

                        var angle = Math.atan2(mx - stage.width / 2, stage.baseY - my)
                        var best = -1
                        var bestGap = page.pointRad
                        for (var i = 0; i < page.seats.length; i++) {
                            var gap = Math.abs(page.seats[i].angle - angle)
                            if (gap < bestGap) {
                                best = i
                                bestGap = gap
                            }
                        }
                        if (best < 0) {
                            return
                        }
                        page.chosen = best
                        page.setLevel(best, 1 - (my - stage.height * page.topShare) / (stage.height * page.spanShare))
                    }

                    onPressed: function (e) {
                        room.forceActiveFocus()
                        page.batonDown = true
                        lastX = e.x
                        lastY = e.y
                        aim(e.x, e.y)
                    }
                    onPositionChanged: function (e) { aim(e.x, e.y) }
                    onReleased: page.batonDown = false
                    onCanceled: page.batonDown = false
                }

                // The conducted tempo from the stroke, as a beat that flashes.
                Row {
                    x: KanteStyle.unit(12)
                    y: KanteStyle.unit(12)
                    spacing: KanteStyle.unit(8)
                    Rectangle {
                        width: KanteStyle.unit(14)
                        height: width
                        radius: width / 2
                        color: stage.lamp
                        opacity: 0.2
                        NumberAnimation on opacity {
                            id: flash
                            running: false
                            from: 1
                            to: 0.2
                            duration: Math.min(page.flashMaxMs, page.msPerMinute / Math.max(1, page.conductedBpm) * page.flashShare)
                        }
                    }
                    QQC2.Label {
                        text: page.t("Takt ", "Beat ") + Math.round(page.conductedBpm) + " bpm"
                        color: stage.ink
                        font: KanteStyle.monoFont(Kirigami.Theme.smallFont.pointSize)
                    }
                }
                // Each beat sets the length of the next one: a binding on `interval` would
                // restart the timer on every tempo change and never let it fire.
                Timer {
                    id: beat
                    function length() { return page.msPerMinute / Math.max(1, page.conductedBpm) }
                    interval: 500
                    running: page.refBpm > 0 && !page.paused
                    onRunningChanged: interval = length()
                    onTriggered: {
                        flash.restart()
                        interval = length()
                        start()
                    }
                }
            }

            // The podium, where the conductor stands.
            Rectangle {
                x: stage.width / 2 - width / 2
                y: stage.baseY - height / 2
                width: KanteStyle.unit(20)
                height: width
                radius: width / 2
                color: stage.ink
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                Layout.fillWidth: true
                text: page.chosen >= 0 ? page.seats[page.chosen].song.title : page.t("Der Taktstock ruht", "The baton rests")
                elide: Text.ElideRight
                color: KanteStyle.textColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.6)
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: page.chosen >= 0
                    ? page.seats[page.chosen].song.artist + " · " + Math.round(page.levels[page.chosen] * 100) + " %"
                    : page.t("Zeig auf ein Stück und zieh die Hand hoch oder runter. Oder ← → wählt, ↑ ↓ regelt.",
                             "Point at a song and raise or lower your hand. Or ← → choose, ↑ ↓ set.")
                elide: Text.ElideRight
                color: KanteStyle.mutedTextColor
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: page.t("Der Takt folgt deinem Strich nur als Anzeige: die Stücke behalten ihr eigenes Tempo.",
                             "The beat follows your stroke as a display only: the songs keep their own tempo.")
                color: KanteStyle.mutedTextColor
                font: Kirigami.Theme.smallFont
                wrapMode: Text.WordWrap
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: stage.tone, text: page.t("Scheibe: Pegel, hoch = laut", "Disc: level, high = loud") },
                    { color: stage.lamp, marker: "ring", text: page.t("Ring: wie laut es gerade klingt", "Ring: how loud it sounds now") },
                    { color: stage.ink, text: page.t("Podium: hier stehst du; die Sitze links langsamer, rechts schneller (bpm)", "Podium: you stand here; seats slower left, quicker right (bpm)") },
                    { color: stage.ink, marker: "ring", text: page.t("Umrandet: der Taktstock zeigt darauf", "Outlined: the baton points at it") }
                ]
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.seats.length === 0
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: page.app.busy !== "" ? page.t("Lade die Sammlung", "Loading the library")
                : page.app.failed !== "" ? page.t("Laden fehlgeschlagen", "Loading failed")
                : page.t("Kein Orchester", "No orchestra")
            text: page.app.busy !== "" ? ""
                : page.app.failed !== "" ? page.app.trouble
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang kein Tempo.",
                             "AudioMuse-AI is missing: without analysis klang knows no tempo.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
