import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."

// Warpsprung: name a destination in a word; the ship flies through a tunnel of rings. Every
// ring is a song on the way (the first is where you are, the last is the destination found by
// AudioMuse's text search, the rest are stepping stones by sound). The rings lie ahead of the
// listener on a spiral and the flight is heard in space:
//
//   ahead (+y)       ring 3 ·  faint, far, dull        z (up)
//                    ring 2 ·  approaching, opening      ^
//                    ring 1 ·  passes round and over     |   (the spiral: x and z
//   behind (-y)      ring 0    gone, dull, fading        +--> x   swing from ring to ring)
//
// Each ring is a source at (x, y, z) = (spiral, (i - leg) x gap, spiral) relative to the
// listener. The lowpass opens with nearness; behind it closes further. The flight speed
// follows the tempo of the nearest ring's song (bpm from the catalog): rings per second =
// base x bpm / 120. The songs themselves play at their own tempo (the engine has no playback
// speed per song). The scene goes out four times a second; the engine glides between.
//
// Screenshot hook (demo build only): --act fly   starts the flight and stands between rings.
ModePage {
    id: page

    title: t("Warpsprung", "Warp jump")
    thought: t(
        "Du wählst ein Ziel mit einem Wort. Das Schiff springt durch einen Tunnel aus Ringen; jeder Ring ist ein Stück auf dem Weg. Das nächste kommt von vorn auf dich zu, wird klar, zieht um dich herum und verklingt hinter dir, während das übernächste schon leise in der Ferne liegt. Die Geschwindigkeit ist der Takt.",
        "You pick a destination with a word. The ship jumps through a tunnel of rings; every ring is a song on the way. The next one comes at you from ahead, grows clear, passes around you and fades behind, while the one after already lies faint in the distance. The speed is the beat.")
    needs: t(
        "AudioMuse: Textsuche für das Ziel, Energie, Stimmung und Tempo für die Zwischenstationen. Orte vorn und hinten: am besten mit Kopfhörern. Die Stücke spielen in ihrem eigenen Tempo; nur der Flug folgt dem Takt.",
        "AudioMuse: text search for the destination, energy, mood and tempo for the stepping stones. Places ahead and behind: best on headphones. The songs play at their own tempo; only the flight follows the beat.")

    // Space: rings are this far apart (m) along the flight; each sits this far off the axis,
    // turning by `turnRad` from ring to ring (the spiral).
    readonly property real gapM: 6
    readonly property real spiralM: 2
    readonly property real turnRad: 1.1
    readonly property real ringGain: 0.9
    // Rings heard: this many rings behind, this many ahead of the listener.
    readonly property real behindRings: 1.0
    readonly property real aheadRings: 2.2
    // Lowpass = clearHz / (1 + d^2 * dull) for d rings away, never below floorHz.
    readonly property real clearHz: 16000
    readonly property real dullAhead: 4
    readonly property real dullBehind: 25
    readonly property real floorHz: 250
    // Flight: rings per second at 120 bpm; a song without a tempo counts as defaultBpm.
    readonly property real ringsPerSec120: 0.06
    readonly property real defaultBpm: 100
    readonly property real idleSpeed: 0.15
    readonly property real easeRate: 2
    readonly property real nudgeRings: 0.25
    readonly property int frameMs: 33
    readonly property int sendMs: 250
    readonly property real glideS: 0.4
    readonly property real quietS: 0.5
    // A song starts between these shares of its length: the middle, not the intro.
    readonly property real startFrom: 0.15
    readonly property real startSpan: 0.3
    // Route: stones between start and destination; songs asked for a word.
    readonly property int stepCount: 4
    readonly property int describeCount: 20
    readonly property int catalogCount: 300
    // Picture: focal length (x the short side), nearest depth (m), ring radius (m).
    readonly property real focalShare: 0.45
    readonly property real nearM: 3.5
    readonly property real ringRadiusM: 1.6
    readonly property real vanishM: -0.4
    readonly property real fadeInM: 1.6
    readonly property real hazeM: 20
    readonly property int starCount: 90
    readonly property real starRate: 0.15
    readonly property real streakGain: 8
    readonly property int labelMinPx: 30
    readonly property int legendAt: KanteStyle.unit(900)
    readonly property real actLeg: 1.4
    // The chips: the label per language and the English text AudioMuse's search understands.
    readonly property var words: [
        { de: "Nacht", en: "Night", q: "night" }, { de: "Nebel", en: "Fog", q: "fog" },
        { de: "Regen", en: "Rain", q: "rain" }, { de: "Groove", en: "Groove", q: "groove" },
        { de: "Ruhe", en: "Calm", q: "calm" }, { de: "Fahrt", en: "Drive", q: "driving" }
    ]

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app ? JSON.parse(app.catalog) : []
    readonly property bool headphones: settings.dsp ? settings.dsp.hearing === "headphones" : false

    // loading: "catalog" | "describe" | "". The route: the songs in flying order, the first
    // where the ship starts. `leg` is the position along it (in rings), `speedNow` the rings
    // per second now. `note` says why there is no route.
    property string waitFor: ""
    property bool seen: false
    property bool catalogFailed: false
    property string word: ""
    property string note: ""
    property var stops: []
    property var begins: []
    property real leg: 0
    property real speedNow: idleSpeed
    property bool flying: false
    property bool launched: false
    readonly property int last: stops.length - 1
    readonly property bool arrived: launched && !flying && last > 0 && leg >= last
    readonly property int nearIndex: stops.length === 0 ? -1 : Math.max(0, Math.min(last, Math.round(leg)))
    readonly property var nearStop: nearIndex >= 0 ? stops[nearIndex] : null
    readonly property real nearBpm: nearStop && nearStop.bpm > 0 ? nearStop.bpm : defaultBpm
    readonly property var stars: makeStars()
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
            return t("Mit Kopfhörern hörst du die Ringe auch hinter und über dir: Einstellungen, „Hören über“.",
                     "With headphones you hear the rings behind and above you too: settings, “Listen on”.")
        }
        if (status.binaural === false) {
            return t("Kopfhörer gewählt, aber dieses Ausgabegerät kann nicht binaural (Einstellungen, „Hören über“): Orte kommen über die Lautsprecher.",
                     "Headphones chosen, but this output device cannot do binaural (settings, “Listen on”): places come through the speakers.")
        }
        return ""
    }

    function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)) }

    // A fixed set of stars: angle, distance from the axis and start depth, all in 0..1.
    function makeStars() {
        var out = []
        for (var i = 0; i < starCount; i++) {
            out.push({ a: Math.abs(Math.sin(i * 12.9898)) * Math.PI * 2,
                       d: Math.abs(Math.sin(i * 78.233)),
                       z: Math.abs(Math.sin(i * 37.719)) })
        }
        return out
    }

    // Ring `i` seen from the ship at `at` rings: depth (m), the picture's centre and radius.
    // The arguments are passed so that bindings follow them.
    function project(i, at, w, h) {
        var dd = (i - at) * gapM
        var s = Math.min(w, h) * focalShare / (dd + nearM)
        var th = i * turnRad
        return { dd: dd, x: w / 2 + spiralM * Math.sin(th) * s, y: h / 2 - spiralM * Math.cos(th) * s, r: ringRadiusM * s }
    }

    // The lowpass of a ring `d` rings ahead (d > 0) or behind: clear near, duller far, and
    // dull sooner once it is behind.
    function lowpass(d) {
        var dull = d >= 0 ? dullAhead : dullBehind
        return Math.max(floorHz, clearHz / (1 + d * d * dull))
    }

    function byId(id) {
        return songs.find(function (s) { return s.id === id })
    }

    // The ship starts at the song playing now if the catalog has it, else a tempo-known one.
    function startSong() {
        var playing = song ? byId(song.id) : null
        return playing || songs.find(function (s) { return s.bpm > 0 }) || songs[0]
    }

    // The route from `from` to `to` through the catalog.
    function plan(from, to) {
        var ids = JSON.parse(app.bridgePath(from.id, to.id, stepCount))
        if (ids.length === 0) {
            return []
        }
        var all = ids[0] === from.id ? ids : [from.id].concat(ids)
        return all.map(byId).filter(function (s) { return s })
    }

    function pickWord(text) {
        var clean = text.trim()
        if (clean === "" || songs.length === 0) {
            return
        }
        flying = false
        word = clean
        note = ""
        waitFor = "describe"
        seen = false
        app.describe(clean, describeCount)
    }

    // The first described song that the catalog knows (a path needs its sound) and that is
    // not the start.
    function arrive() {
        var begin = startSong()
        var found = app.failed === "describe" ? [] : JSON.parse(app.described)
        var dest = found.map(function (s) { return byId(s.id) })
            .find(function (s) { return s && s.id !== begin.id })
        var route = dest ? plan(begin, dest) : []
        if (launched) {
            app.scene("[]", quietS)
        }
        stops = route
        begins = route.map(function (s) { return (s.duration || 0) * (startFrom + Math.random() * startSpan) })
        leg = 0
        launched = false
        note = route.length > 1 ? ""
            : app.failed === "describe" ? t("Die Suche ließ sich nicht ausführen; oben steht, warum.", "The search could not be run; the reason is at the top.")
            : found.length === 0 ? t("AudioMuse fand zu „" + word + "“ nichts.", "AudioMuse found nothing for “" + word + "”.")
            : dest ? t("Zwischen Start und Ziel zu „" + word + "“ ließ sich kein Weg legen.",
                       "No path could be laid between the start and the destination for “" + word + "”.")
            : t("Zu „" + word + "“ gibt es keinen Weg: die Funde sind nicht unter den analysierten Stücken.",
                "There is no way to “" + word + "”: the finds are not among the analysed songs.")
        if (act === "fly" && route.length > 1) {
            leg = actLeg
            go()
        }
    }

    function loaded(what) {
        if (what === "catalog") {
            catalogFailed = app.failed === what
            if (songs.length > 0) {
                pickWord(words[1].q)
            }
            return
        }
        arrive()
    }

    function go() {
        if (stops.length < 2) {
            return
        }
        if (leg >= last) {
            leg = 0
        }
        launched = true
        flying = true
    }

    function toggle() {
        if (flying) {
            flying = false
            return
        }
        go()
    }

    function nudge(by) {
        if (stops.length > 0) {
            leg = clamp(leg + by, 0, last)
        }
    }

    // One frame: the ship eases to the tempo of the nearest ring's song and moves on.
    function advance() {
        var dt = frameMs / 1000
        var target = flying ? ringsPerSec120 * nearBpm / 120 : idleSpeed * ringsPerSec120
        speedNow += (target - speedNow) * Math.min(1, dt * easeRate)
        if (!flying) {
            return
        }
        leg = Math.min(last, leg + speedNow * dt)
        if (leg >= last) {
            flying = false
        }
    }

    // Four times a second: the rings near the ship at their places, the lowpass by nearness;
    // then off to the engine. The rest of the rings is left out and fades.
    function send() {
        var parts = []
        stops.forEach(function (s, i) {
            var d = i - leg
            if (d <= -behindRings || d > aheadRings) {
                return
            }
            var th = i * turnRad
            parts.push({
                id: s.id,
                gain: ringGain,
                start: begins[i],
                place: { x: spiralM * Math.sin(th), y: d * gapM, z: spiralM * Math.cos(th) },
                strip: { lowpass: lowpass(d) }
            })
        })
        if (parts.length > 0) {
            app.scene(JSON.stringify(parts), glideS)
        }
    }

    Component.onCompleted: {
        waitFor = "catalog"
        app.loadCatalog(catalogCount)
    }

    // The load that was asked for is done when `busy` goes from it back to empty.
    Connections {
        target: page.app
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
            var what = page.waitFor
            page.seen = false
            page.waitFor = ""
            page.loaded(what)
        }
    }

    Timer {
        interval: page.frameMs
        running: page.stops.length > 0 && !page.paused
        repeat: true
        onTriggered: {
            page.advance()
            tunnel.requestPaint()
        }
    }

    Timer {
        interval: page.sendMs
        running: page.launched && !page.paused
        repeat: true
        triggeredOnStart: true
        onTriggered: page.send()
    }

    // One ring: its song's title above it, glowing with the level heard.
    component Ring: Item {
        id: ring

        required property var host
        required property var info
        required property int index
        readonly property var view: host.project(index, host.leg, stage.width, stage.height)
        readonly property real level: host.heard[info.id] || 0
        readonly property bool target: index === host.last
        readonly property color tint: target ? stage.lamp : index === 0 ? stage.ink : stage.beam

        visible: view.dd > host.vanishM && view.r < stage.width * 4
        opacity: host.clamp((view.dd - host.vanishM) / host.fadeInM, 0, 1) / (1 + Math.max(0, view.dd) / host.hazeM)
        x: view.x - view.r
        y: view.y - view.r
        width: view.r * 2
        height: width

        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: "transparent"
            border.color: ring.tint
            border.width: Math.max(1, ring.view.r * 0.03) + Math.min(1, ring.level * 4) * 3
        }
        QQC2.Label {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.top }
            visible: ring.view.r > host.labelMinPx && ring.view.y - ring.view.r > 0
            width: Math.min(implicitWidth, stage.width / 2)
            elide: Text.ElideRight
            text: (ring.index + 1) + " · " + ring.info.title
            color: ring.tint
            font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
        }
        KanteHoverTip {
            text: ring.info.title + ", " + ring.info.artist + (ring.info.bpm > 0 ? " · " + Math.round(ring.info.bpm) + " bpm" : "")
        }
    }

    ColumnLayout {
        anchors { fill: parent; margins: KanteStyle.unit(16) }
        spacing: KanteStyle.unit(8)
        visible: page.songs.length > 0

        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            activeFocusOnTab: true
            focus: true
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Tunnel aus Ringen, jeder ein Stück. Leertaste startet und hält den Flug an, Pfeil links und rechts fliegt zurück und vor.",
                                    "Tunnel of rings, each a song. Space starts and stops the flight, arrow left and right fly back and forward.")
            Keys.onSpacePressed: page.toggle()
            Keys.onReturnPressed: page.toggle()
            Keys.onLeftPressed: page.nudge(-page.nudgeRings)
            Keys.onRightPressed: page.nudge(page.nudgeRings)

            readonly property color ink: KanteStyle.stageTextColor
            readonly property color beam: KanteStyle.stageLabelColor("cyan")
            readonly property color lamp: KanteStyle.stageLabelColor("yellow")

            // Stars streaking past; the faster the ship, the longer the streaks.
            Canvas {
                id: tunnel
                anchors.fill: parent

                onPaint: {
                    var ctx = getContext("2d")
                    var w = width
                    var h = height
                    var cx = w / 2
                    var cy = h / 2
                    ctx.clearRect(0, 0, w, h)
                    ctx.lineWidth = 1.2
                    page.stars.forEach(function (s) {
                        var zz = ((s.z - page.leg * page.starRate) % 1 + 1) % 1
                        var r = (0.12 + s.d) * Math.max(w, h) * 0.5 / (zz + 0.1) * 0.35
                        var r2 = r * (1 + page.speedNow * page.streakGain)
                        ctx.strokeStyle = Qt.rgba(stage.ink.r, stage.ink.g, stage.ink.b, 1 - zz)
                        ctx.beginPath()
                        ctx.moveTo(cx + Math.cos(s.a) * r, cy + Math.sin(s.a) * r)
                        ctx.lineTo(cx + Math.cos(s.a) * r2, cy + Math.sin(s.a) * r2)
                        ctx.stroke()
                    })

                    // The way: a line through the rings still ahead.
                    ctx.strokeStyle = Qt.rgba(stage.beam.r, stage.beam.g, stage.beam.b, 0.35)
                    ctx.beginPath()
                    ctx.moveTo(cx, cy)
                    page.stops.forEach(function (s, i) {
                        var v = page.project(i, page.leg, w, h)
                        if (v.dd > 0) {
                            ctx.lineTo(v.x, v.y)
                        }
                    })
                    ctx.stroke()
                }
            }

            Repeater {
                model: page.stops
                delegate: Ring {
                    required property var modelData
                    host: page
                    info: modelData
                }
            }

            TapHandler { onTapped: stage.forceActiveFocus() }

            // The route as a list: every ring by number and title, the nearest one bright.
            Column {
                anchors { left: parent.left; top: parent.top; margins: KanteStyle.unit(12) }
                width: stage.width / 3

                Repeater {
                    model: page.stops
                    delegate: QQC2.Label {
                        required property var modelData
                        required property int index
                        width: parent.width
                        elide: Text.ElideRight
                        text: (index + 1) + " · " + modelData.title
                        color: index === page.nearIndex ? stage.ink : index === page.last ? stage.lamp : stage.beam
                        opacity: index === page.nearIndex ? 1 : 0.7
                        font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, index === page.nearIndex)
                    }
                }
            }
            QQC2.Label {
                anchors { left: parent.left; bottom: parent.bottom; margins: KanteStyle.unit(12) }
                visible: page.launched
                text: page.t("Flugtempo ", "Flight speed ") +Math.round(page.speedNow / page.ringsPerSec120 * 120) + " bpm"
                color: stage.ink
                font: KanteStyle.monoFont(KanteStyle.smallFont.pointSize, false)
            }

            // The key sits on a surface of the theme, so its own colours stay readable.
            Rectangle {
                anchors { right: parent.right; top: parent.top; margins: KanteStyle.unit(12) }
                width: Math.min(legend.implicitWidth, stage.width / 3) + KanteStyle.unit(12)
                height: legend.implicitHeight + KanteStyle.unit(12)
                color: KanteStyle.backgroundColor
                visible: stage.width > page.legendAt && page.stops.length > 1

                KanteLegend {
                    id: legend
                    anchors { fill: parent; margins: KanteStyle.unit(6) }
                    model: [
                        { color: stage.beam, marker: "ring", text: page.t("Ring: ein Stück der Route, dicker = lauter", "Ring: a song of the route, thicker = louder") },
                        { color: stage.lamp, marker: "ring", text: page.t("Ziel", "Destination") },
                        { color: stage.ink, marker: "ring", text: page.t("Start", "Start") },
                        { color: stage.beam, marker: "line", text: page.t("Weg voraus", "Way ahead") }
                    ]
                }
            }

            KanteBrackets { anchors.fill: parent; active: stage.activeFocus }
        }

        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.stops.length > 1
            text: page.stops.length < 2 ? "" : !page.launched ? page.t("Bereit: " + (page.stops.length - 1) + " Sprünge bis „" + page.stops[page.last].title + "“.",
                                          "Ready: " + (page.stops.length - 1) + " jumps to “" + page.stops[page.last].title + "”.")
                : page.arrived ? page.t("Angekommen: „" + page.stops[page.last].title + "“, " + page.stops[page.last].artist + ".",
                                        "Arrived: “" + page.stops[page.last].title + "”, " + page.stops[page.last].artist + ".")
                : page.t("Ring " + (page.nearIndex + 1) + "/" + page.stops.length + ": „" + page.nearStop.title + "“, " + page.nearStop.artist
                         + (page.nearIndex < page.last ? "; voraus: „" + page.stops[page.nearIndex + 1].title + "“." : "."),
                         "Ring " + (page.nearIndex + 1) + "/" + page.stops.length + ": “" + page.nearStop.title + "”, " + page.nearStop.artist
                         + (page.nearIndex < page.last ? "; ahead: “" + page.stops[page.nearIndex + 1].title + "”." : "."))
            color: KanteStyle.strongTextColor
            elide: Text.ElideRight
        }
        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.note !== ""
            text: page.note
            color: KanteStyle.warningColor
            wrapMode: Text.WordWrap
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: KanteStyle.unit(8)

            KanteSectionLabel { text: page.t("Ziel", "Target") }
            Flow {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(6)

                Repeater {
                    model: page.words
                    delegate: KanteChip {
                        required property var modelData
                        text: page.t(modelData.de, modelData.en)
                        choice: true
                        checked: page.word === modelData.q
                        enabled: page.waitFor === ""
                        onClicked: page.pickWord(modelData.q)
                    }
                }
            }
            KanteTextField {
                Layout.preferredWidth: KanteStyle.unit(160)
                placeholderText: page.t("Eigenes Wort, englisch", "Own word, in English")
                enabled: page.waitFor === ""
                onAccepted: page.pickWord(text)
            }
            KanteButton {
                emphasis: KanteButton.Emphasis.Primary
                raised: true
                busy: page.waitFor !== ""
                enabled: page.stops.length > 1
                text: page.flying ? page.t("Anhalten", "Stop")
                    : page.arrived ? page.t("Nochmal", "Again")
                    : page.t("Sprung", "Jump")
                onClicked: {
                    stage.forceActiveFocus()
                    page.toggle()
                }
            }
        }
        QQC2.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: page.hearingNote !== ""
            text: page.hearingNote
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
            wrapMode: Text.WordWrap
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        width: Math.min(parent.width - KanteStyle.unit(32), KanteStyle.unit(420))
        visible: page.songs.length === 0
        spacing: KanteStyle.unit(12)

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
            visible: running
        }
        KanteEmptyState {
            Layout.fillWidth: true
            visible: page.app.busy === ""
            title: page.catalogFailed ? page.t("Katalog nicht geladen", "Catalog not loaded")
                : page.t("Keine analysierten Stücke", "No analysed songs")
            text: page.catalogFailed
                ? page.t("Der Katalog ließ sich nicht laden; oben steht, warum.", "The catalog could not be loaded; the reason is at the top.")
                : page.t("Der Warpsprung braucht AudioMuse-AI: es sucht das Ziel nach einem Wort und kennt Klang und Tempo der Stücke dazwischen. Ohne analysierte Stücke gibt es keine Ringe.",
                         "The warp jump needs AudioMuse-AI: it finds the destination from a word and knows the sound and tempo of the songs between. Without analysed songs there are no rings.")
        }
    }
}
