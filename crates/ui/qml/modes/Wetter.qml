import QtQuick
import QtQuick.Shapes
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "labels.js" as Labels

// Wetter: the sky is the space valence (overcast to bright) x energy (calm to storm).
// The person drags or taps to set the weather. Music never stops:
//
//   ground  the song nearest the weather plays on; it changes over a slow crossfade when
//           the point drifts away or it has played long enough
//   gusts   the wind carries other songs in earshot to the ear: each starts somewhere in
//           its song, swells and blows away. Calm: one now and then; storm: up to four,
//           shorter and louder, over each other.
//
//   gain  ▲    ground ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
//         │      gust  ╱╲        ╱‾‾╲    ╱╲
//         └──────────────────────────────────────▶ time
//
// Every level is set here and sent as a scene (app.scene) four times a second; the
// engine glides between. The point drifts by itself.
//
// Screenshot hook (demo build only): --act storm | sun | fog sets the weather and holds it.
ModePage {
    id: page
    byPointer: true

    title: t("Wetter", "Weather")
    thought: t(
        "Oft hören wir keine Lieder, wir wohnen in einem Klima. Niemand wählt einen Regentropfen aus. Hier stellst du die Wetterlage ein, und was dazu passt, zieht von selbst durch.",
        "Often we do not hear songs, we live in a climate. Nobody picks a raindrop. Here you set the weather, and what fits drifts through by itself.")
    needs: t(
        "Energie und Stimmung je Stück aus AudioMuse; Navidrome liefert nur den Stream.",
        "Energy and mood per song from AudioMuse; Navidrome only delivers the stream.")

    // How far a weather reaches in the valence x energy space.
    readonly property real earshot: 0.28
    // The ground song changes when the point is further than this share of earshot away.
    readonly property real leaveShare: 0.8
    // ... or after this long.
    readonly property int groundStayMs: 90000
    readonly property real groundFadeS: 6
    readonly property real groundGain: 0.85
    readonly property int tickMs: 33
    // Voices are sent this often; the engine glides over `glideS` between.
    readonly property int voiceMs: 250
    readonly property real glideS: 0.5
    readonly property int maxGusts: 4
    // Chance per voice tick that a missing gust starts: about one every few seconds.
    readonly property real gustChance: 0.1
    // A gust lives `gustLifeS` minus `gustStormShortS` x energy, give or take `gustJitterS`.
    readonly property real gustLifeS: 16
    readonly property real gustStormShortS: 9
    readonly property real gustJitterS: 3
    // Peak level of a gust: base plus energy share, times how close its song is.
    readonly property real gustPeakBase: 0.2
    readonly property real gustPeakStorm: 0.4
    // A gust starts between these shares of its song: the middle, not the intro.
    readonly property real gustStartFrom: 0.2
    readonly property real gustStartSpan: 0.5
    // Drift per tick and the slow periods of its two directions (rad per second).
    readonly property real driftStep: 0.00035
    readonly property real driftValenceRate: 0.13
    readonly property real driftEnergyRate: 0.09
    readonly property int recentKept: 8
    // How far (in sky widths) a gust's cloud is blown while it passes, at medium wind.
    readonly property real gustTravel: 0.25
    // A cloud shows its title from this closeness on.
    readonly property real titleCloseness: 0.35
    // Pointer distance (in grid units) within which a cloud answers the hover.
    readonly property real hoverReach: Kirigami.Units.gridUnit * 1.6
    // Words: energy and valence thresholds.
    readonly property var windSteps: [0.25, 0.5, 0.75]
    readonly property var lightSteps: [0.3, 0.55, 0.8]

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property var songs: app && load.phase === "ok" ? JSON.parse(app.catalog) : []

    property real valence: 0.55
    property real energy: 0.3
    property bool held: false
    property bool started: false
    property var recent: []
    // The ground song and when it began; the one before fades out.
    property var current: null
    property real pickedAt: 0
    property var leaving: null
    // Gusts: [{song, born (ms), life (s), peak, start (s)}].
    property var gusts: []
    property real clock: 0
    property var pointed: null
    // Gain per song id, from the engine. Not the page's `loudBySong` (loudness of the signal):
    // a cloud glows evenly through quiet passages.
    readonly property var heard: {
        var levels = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            levels[voices[i].id] = voices[i].level
        }
        return levels
    }

    function clamp(v) { return Math.max(0, Math.min(1, v)) }

    function mix(a, b, share) {
        return Qt.rgba(a.r + (b.r - a.r) * share, a.g + (b.g - a.g) * share, a.b + (b.b - a.b) * share, 1)
    }

    function dist(song) { return Math.hypot(song.valence - valence, song.energy - energy) }

    function word(steps, value) {
        for (var i = 0; i < steps.length; i++) {
            if (value < steps[i]) {
                return i
            }
        }
        return steps.length
    }

    readonly property string report: {
        var winds = [t("Windstill", "Calm"), t("Leichte Brise", "Light breeze"), t("Frischer Wind", "Fresh wind"), t("Sturm", "Storm")]
        var lights = [t("schwer verhangen", "heavily overcast"), t("bedeckt", "overcast"), t("aufgelockert", "broken clouds"), t("strahlend", "radiant")]
        return winds[word(windSteps, energy)] + ", " + lights[word(lightSteps, valence)]
    }

    function setPoint(x, y) {
        valence = clamp(x / sky.width)
        energy = clamp(1 - y / sky.height)
    }

    // A new ground song: the one nearest the point, not one of the last few.
    function pick() {
        var id = app.nearest(valence, energy, JSON.stringify(recent))
        if (id === "") {
            return
        }
        recent = recent.concat([id]).slice(-recentKept)
        if (current) {
            leaving = { song: current, since: Date.now() }
        }
        current = songs.find(function (s) { return s.id === id }) || null
        pickedAt = Date.now()
        gusts = gusts.filter(function (g) { return g.song.id !== id })
    }

    // How many gusts the wind carries now: one in calm, up to `maxGusts` in a storm.
    function gustsWanted() {
        return 1 + Math.round(clamp((energy - 0.4) / 0.6) * (maxGusts - 1))
    }

    // A gust's level at `now`: a swell and a fade, sin^1.5 over its life.
    function gustGain(gust, now) {
        var phase = (now - gust.born) / 1000 / gust.life
        if (phase <= 0 || phase >= 1) {
            return 0
        }
        return gust.peak * Math.pow(Math.sin(Math.PI * phase), 1.5)
    }

    // Where in its life a song's gust is (0..1), or -1: its cloud travels with the wind.
    function gustPhase(id) {
        var now = Date.now()
        for (var i = 0; i < gusts.length; i++) {
            if (gusts[i].song.id === id) {
                return clamp((now - gusts[i].born) / 1000 / gusts[i].life)
            }
        }
        return -1
    }

    // A song in earshot the wind may carry: not the ground, not already blowing, closer
    // ones likelier.
    function gustSong() {
        var taken = {}
        gusts.forEach(function (g) { taken[g.song.id] = true })
        if (current) {
            taken[current.id] = true
        }
        var near = songs.filter(function (s) { return !taken[s.id] && dist(s) < earshot })
        if (near.length === 0) {
            return null
        }
        var weights = near.map(function (s) { return 1 - dist(s) / earshot })
        var total = weights.reduce(function (a, b) { return a + b }, 0)
        var roll = Math.random() * total
        for (var i = 0; i < near.length; i++) {
            roll -= weights[i]
            if (roll <= 0) {
                return near[i]
            }
        }
        return near[near.length - 1]
    }

    function spawnGust(now) {
        var song = gustSong()
        if (!song) {
            return
        }
        var life = gustLifeS - gustStormShortS * energy + (Math.random() * 2 - 1) * gustJitterS
        var closeness = 1 - dist(song) / earshot
        gusts = gusts.concat([{
            song: song,
            born: now,
            life: Math.max(4, life),
            peak: (gustPeakBase + gustPeakStorm * energy) * (0.5 + 0.5 * closeness),
            start: (song.duration || 0) * (gustStartFrom + Math.random() * gustStartSpan)
        }])
    }

    // Four times a second: ground, the one fading out, the gusts; then off to the engine.
    function sing() {
        if (!started || !current) {
            return
        }
        var now = Date.now()
        gusts = gusts.filter(function (g) { return now - g.born < g.life * 1000 })
        if (gusts.length < gustsWanted() && Math.random() < gustChance) {
            spawnGust(now)
        }

        var fadeIn = clamp((now - pickedAt) / 1000 / groundFadeS)
        var voices = [{ id: current.id, gain: groundGain * fadeIn, start: 0 }]
        if (leaving) {
            var fadeOut = 1 - clamp((now - leaving.since) / 1000 / groundFadeS)
            if (fadeOut > 0) {
                voices.push({ id: leaving.song.id, gain: groundGain * fadeOut, start: 0 })
            } else {
                leaving = null
            }
        }
        gusts.forEach(function (g) {
            voices.push({ id: g.song.id, gain: gustGain(g, now), start: g.start })
        })
        app.scene(JSON.stringify(voices), glideS)
    }

    function begin() {
        if (started || songs.length === 0) {
            return
        }
        started = true
        var acts = { storm: [0.2, 0.9], sun: [0.9, 0.35], fog: [0.2, 0.12] }
        if (acts[act]) {
            valence = acts[act][0]
            energy = acts[act][1]
        }
        pick()
        // The first song comes in at once, not out of silence.
        pickedAt = Date.now() - groundFadeS * 1000
        sing()
    }

    function tick() {
        clock += tickMs / 1000
        if (!held && act === "") {
            valence = clamp(valence + Math.sin(clock * driftValenceRate) * driftStep)
            energy = clamp(energy + Math.cos(clock * driftEnergyRate) * driftStep)
        }
        if (!started) {
            return
        }
        var gone = !current || dist(current) > earshot * leaveShare || Date.now() - pickedAt > groundStayMs
        if (gone && !held && !leaving) {
            pick()
        }
    }

    // The song under the pointer, for the tooltip.
    function songAt(x, y) {
        var best = null
        var bestD = hoverReach
        for (var i = 0; i < songs.length; i++) {
            var d = Math.hypot(songs[i].valence * sky.width - x, (1 - songs[i].energy) * sky.height - y)
            if (d < bestD) {
                best = songs[i]
                bestD = d
            }
        }
        return best
    }

    onSongsChanged: begin()
    Component.onCompleted: {
        load.request = app.loadCatalog(300)
        begin()
    }

    // Paused, the weather holds still too: no drift, no new ground song.
    Timer {
        interval: page.tickMs
        running: !page.paused
        repeat: true
        onTriggered: page.tick()
    }
    Timer {
        interval: page.voiceMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.sing()
    }

    Item {
        id: sky
        anchors.fill: parent
        visible: page.songs.length > 0

        // Overcast is blue, half way cyan, bright yellow.
        readonly property color weather: page.valence < 0.5
            ? page.mix(KanteStyle.stageLabelColor("blue"), KanteStyle.stageLabelColor("cyan"), page.valence * 2)
            : page.mix(KanteStyle.stageLabelColor("cyan"), KanteStyle.stageLabelColor("yellow"), page.valence * 2 - 1)
        readonly property color ink: KanteStyle.stageTextColor

        // The near clouds that show their title: nearest first, none on another.
        readonly property var titled: {
            var rule = { spots: [[0, 0]], h: letters.height, gapX: 0, gapY: 0, full: Labels.Full.Drop,
                         left: -width, right: 2 * width, top: -height, bottom: 2 * height }
            var taken = []
            return page.songs
                .map(function (s) { return { song: s, away: page.dist(s) } })
                .filter(function (c) { return 1 - c.away / page.earshot > page.titleCloseness })
                .sort(function (a, b) { return a.away - b.away })
                .filter(function (c) {
                    var at = { x: c.song.valence * width, y: (1 - c.song.energy) * height }
                    return Labels.place(at, letters.advanceWidth(c.song.title), rule, taken) !== null
                })
                .map(function (c) { return c.song.id })
        }
        FontMetrics { id: letters }

        // One clock for the sky and the clouds.
        property real time: 0
        NumberAnimation on time { from: 0; to: 3600; duration: 3600 * 1000; loops: Animation.Infinite; running: !page.paused }

        // The sky itself: drifting cloud layers and rain (shaders/sky.frag).
        ShaderEffect {
            anchors.fill: parent
            property real time: sky.time
            property real wind: page.energy
            property real cover: 1 - page.valence
            property real light: page.valence
            property real aspect: width / Math.max(1, height)
            property color dull: page.mix(sky.weather, KanteStyle.stageColor, 0.75)
            property color bright: page.mix(sky.weather, KanteStyle.stageColor, 0.35)
            property color cloud: page.mix(sky.ink, KanteStyle.stageColor, 0.55)
            fragmentShader: "qrc:/klang/shaders/sky.frag.qsb"
        }

        // Songs as clouds: only those near the weather show. A heard song glows; a gust's
        // cloud is blown across as it passes, downwind of where its song lives.
        Repeater {
            model: page.songs
            delegate: ShaderEffect {
                id: cloud
                required property var modelData
                readonly property real near: Math.max(0, 1 - page.dist(modelData) / page.earshot)
                readonly property real level: page.heard[modelData.id] || 0
                readonly property real phase: level > 0 ? page.gustPhase(modelData.id) : -1
                readonly property real blown: phase < 0 ? 0 : (phase - 0.5) * page.gustTravel * (0.5 + page.energy)
                readonly property real size: KanteStyle.unit(40) + near * KanteStyle.unit(80) + level * KanteStyle.unit(90)

                visible: near > 0 || level > 0.01
                x: (modelData.valence + blown) * sky.width - width / 2
                y: (1 - modelData.energy) * sky.height - height / 2
                width: size
                height: size

                property real time: sky.time
                property real glow: Math.min(1, level * 1.4)
                property real seed: (modelData.valence * 7.3 + modelData.energy * 3.1) % 1
                property real density: 0.18 + near * 0.3 + level * 0.4
                property color colour: page.mix(sky.ink, KanteStyle.stageColor, 0.35)
                property color core: sky.ink
                fragmentShader: "qrc:/klang/shaders/puff.frag.qsb"

                Behavior on x { NumberAnimation { duration: page.voiceMs } }

                QQC2.Label {
                    anchors.centerIn: parent
                    width: Math.max(parent.width * 1.6, KanteStyle.unit(90))
                    opacity: Math.max(sky.titled.indexOf(cloud.modelData.id) >= 0 ? 0.7 : 0, Math.min(1, cloud.level * 3))
                    visible: opacity > 0
                    horizontalAlignment: Text.AlignHCenter
                    text: cloud.modelData.title
                    color: sky.ink
                    // A dark edge: a sounding cloud is as bright as its title.
                    style: Text.Outline
                    styleColor: KanteStyle.stageColor
                    font.bold: cloud.level > 0.3
                    elide: Text.ElideRight
                }
            }
        }

        // The high: where the person stands, as far as it reaches.
        // An ellipse: the range is a circle in the sky's own units, stretched to the window.
        Shape {
            id: range
            x: page.valence * sky.width - width / 2
            y: (1 - page.energy) * sky.height - height / 2
            width: page.earshot * 2 * sky.width
            height: page.earshot * 2 * sky.height
            opacity: KanteStyle.dimOpacity
            ShapePath {
                strokeColor: sky.ink
                strokeWidth: KanteStyle.lineWidth
                fillColor: "transparent"
                PathAngleArc {
                    centerX: range.width / 2
                    centerY: range.height / 2
                    radiusX: range.width / 2
                    radiusY: range.height / 2
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }

        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            // Above the labels: Plasma's Label would take the pointer from it.
            z: 1
            cursorShape: Qt.CrossCursor
            onPressed: function (m) {
                page.held = true
                page.setPoint(m.x, m.y)
            }
            onPositionChanged: function (m) {
                if (pressed) {
                    page.setPoint(m.x, m.y)
                }
                page.pointed = page.songAt(m.x, m.y)
            }
            onReleased: page.held = false
            onExited: page.pointed = null
        }

        KanteHoverTip {
            target: touch
            text: page.pointed && !touch.pressed ? page.pointed.title + " · " + page.pointed.artist : ""
        }

        // The four axis words.
        KanteSectionLabel {
            anchors { top: parent.top; horizontalCenter: parent.horizontalCenter; topMargin: page.headRoom }
            text: page.t("Sturm", "Storm")
            color: sky.ink
        }
        KanteSectionLabel {
            anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter; bottomMargin: page.margin }
            text: page.t("Windstille", "Calm")
            color: sky.ink
        }
        KanteSectionLabel {
            anchors { left: parent.left; verticalCenter: parent.verticalCenter; leftMargin: page.margin }
            text: page.t("trüb", "overcast")
            color: sky.ink
        }
        KanteSectionLabel {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter; rightMargin: page.margin }
            text: page.t("heiter", "bright")
            color: sky.ink
        }

        // The weather report: wind and light in words, and what plays.
        Rectangle {
            id: reportCard
            anchors { left: parent.left; bottom: parent.bottom; margins: page.margin; bottomMargin: page.margin + Kirigami.Units.gridUnit * 1.5 }
            width: Math.min(report.implicitWidth + Kirigami.Units.largeSpacing * 2, sky.width - page.margin * 2)
            height: report.implicitHeight + Kirigami.Units.largeSpacing * 2
            color: KanteStyle.tint(KanteStyle.stageColor, 0.7)

            ColumnLayout {
                id: report
                anchors { fill: parent; margins: Kirigami.Units.largeSpacing }
                spacing: Kirigami.Units.smallSpacing

                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.report
                    color: sky.ink
                    wrapMode: Text.WordWrap
                    font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 2.2)
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.current
                        ? page.current.title + " · " + page.current.artist + " · " + page.current.bpm + " bpm"
                        : page.t("Tippe in den Himmel", "Tap the sky")
                    color: sky.ink
                    elide: Text.ElideRight
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    visible: page.gusts.length > 0
                    text: page.t("Im Wind: ", "On the wind: ") + page.gusts.map(function (g) { return g.song.title }).join(" · ")
                    color: page.stageMutedColor
                    elide: Text.ElideRight
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    text: page.t("Du stellst das Wetter ein, nicht das Lied.", "You set the weather, not the song.")
                    color: page.stageMutedColor
                    wrapMode: Text.WordWrap
                }
            }
        }

        // The legend sits on a surface of the theme, so its own colours stay readable. Where it
        // does not fit beside the report, it sits above it.
        Rectangle {
            readonly property bool stacked: reportCard.width + width + 3 * page.margin > sky.width
            anchors {
                right: parent.right; bottom: parent.bottom; margins: page.margin
                bottomMargin: page.margin + Kirigami.Units.gridUnit * 1.5 + (stacked ? reportCard.height + Kirigami.Units.largeSpacing : 0)
            }
            width: Math.min(legend.implicitWidth, sky.width / 2) + Kirigami.Units.largeSpacing
            height: legend.implicitHeight + Kirigami.Units.largeSpacing
            color: KanteStyle.backgroundColor

            KanteLegend {
                id: legend
                anchors { fill: parent; margins: Kirigami.Units.smallSpacing }
                model: [
                    { color: Qt.alpha(KanteStyle.textColor, 0.5), text: page.t("Wolke: Stück in Hörweite, hell: es klingt", "Cloud: song in earshot, bright: it sounds") },
                    { color: KanteStyle.textColor, marker: "ring", text: page.t("Ring: dein Wetter", "Ring: your weather") }
                ]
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
        emptyTitle: page.t("Keine Wolken", "No clouds")
        emptyText: page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        museText: page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Stimmung noch Energie.",
                         "AudioMuse-AI is missing: without analysis klang knows neither mood nor energy.")
    }
}
