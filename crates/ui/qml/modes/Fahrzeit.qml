import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Fahrzeit: the person says how long the way is and what shape the energy should take; the
// mode lays songs along that arc so that their lengths add up to the time.
//
//   energy 1 |        ,-'''-.            line: the arc (dashed)
//            |   ,.--'  ▐█▌   '-.        bar:  one song, as wide as it is long and
//            |  ▐█▌ ▐█▌ ▐█▌ ▐█▌ ▐█▌              as high as its energy
//          0 +----------|---------> min  |:   "now", moves with the playing song
//
// For every point in time the unused song whose energy is nearest the arc is taken (valence
// near the middle breaks ties). The player has no planning to a total length: the page plans
// from the catalog's song lengths and plays the list with after = "stop".
// The end: a last song that fits plays to its own end and the player goes idle (status.song
// empty); the drive ends then. A last song that is longer than the rest is cut: the page
// calls `stop()` at the minute, a hard stop (the player has no fade-out of a stop).
//
// Screenshot hook (demo build only, window.arg): --act go  starts the journey (34 min, wave).
ModePage {
    id: page

    title: t("Fahrzeit", "Journey time")
    thought: t(
        "Du sagst nicht, was du hören willst, sondern wie lange du unterwegs bist. Klang legt einen Bogen aus Liedern, der an der Haustür endet.",
        "You do not say what you want to hear, but how long you are on the way. Klang lays an arc of songs that ends at your front door.")
    needs: t(
        "Länge, Energie und Stimmung je Lied aus AudioMuse-AI. Der Player plant nicht auf eine Gesamtdauer: die Seite rechnet die Liste selbst und spielt sie mit playList, nach dem letzten Lied ist Stille. Passt das letzte Lied nicht mehr, hält die Seite mit stop() zur Minute an, ohne Ausblenden: es wird hart gekappt. Überblendungen zwischen den Liedern verkürzen die Fahrt etwas.",
        "Length, energy and mood per song from AudioMuse-AI. The player does not plan to a total length: the page works out the list itself and plays it with playList; after the last song there is silence. If the last song no longer fits, the page stops with stop() at the minute, without a fade: it is cut hard. Transitions between songs shorten the drive a little.")

    // The arcs: energy 0..1 over the journey 0..1.
    readonly property var arcs: [
        { id: "rise", de: "Aufstieg", en: "Rise", at: function (f) { return 0.2 + 0.7 * f } },
        { id: "wave", de: "Welle", en: "Wave", at: function (f) { return 0.5 + 0.35 * Math.sin(f * 2 * Math.PI - Math.PI / 2) } },
        { id: "plateau", de: "Plateau", en: "Plateau", at: function (f) { return 0.65 } },
        { id: "fall", de: "Abstieg", en: "Fall", at: function (f) { return 0.85 - 0.65 * f } }
    ]
    readonly property int minutesMin: 10
    readonly property int minutesMax: 90
    readonly property int minutesStart: 34
    readonly property int catalogCount: 300
    readonly property real fadeSeconds: 6
    // A song shorter than this is no candidate; a rest shorter than this ends the plan.
    readonly property real songMin: 60
    readonly property real tailMin: 45
    // Where in a song the arc is read: about half an average song after its start.
    readonly property real midGuess: 180
    readonly property real moodMid: 0.5
    readonly property real moodWeight: 0.25
    readonly property int tickMs: 500
    readonly property int keyStepMin: 1
    readonly property int keyJumpMin: 10
    readonly property string act: window ? window.arg("--act", "") : ""

    readonly property var songs: app ? JSON.parse(app.catalog) : []
    readonly property var usable: songs.filter(function (s) { return s.duration >= songMin && s.energy !== undefined && s.energy !== null })
    readonly property string songId: song ? song.id : ""

    property int minutes: minutesStart
    property int arcIndex: 1
    property var plan: []
    property bool running: false
    property bool started: false
    property real clock: 0
    property real startedAt: 0
    property int pointedAt: -1
    // The song playing when "Set off" was pressed: it is not part of the drive.
    property string songBefore: ""

    readonly property real total: minutes * 60
    readonly property var arc: arcs[arcIndex]
    readonly property int playingAt: plan.findIndex(function (p) { return p.song.id === songId })
    readonly property bool cutLast: plan.length > 0 && plan[plan.length - 1].cut
    // Seconds into the journey: the playing song's place plus its position, else the clock.
    readonly property real elapsed: !running ? 0
        : started && playingAt >= 0 ? plan[playingAt].at + Math.min(plan[playingAt].len, Number(status.position || 0))
        : Math.max(0, clock - startedAt)
    // Where the plan ends: the minute, unless the songs end sooner.
    readonly property real planEnd: plan.length === 0 ? total : plan[plan.length - 1].at + plan[plan.length - 1].len
    readonly property date arrival: new Date(((running ? startedAt : clock) + planEnd) * 1000)

    // The plan: songs along the arc, each used once, the last one cut to the time.
    function build() {
        pointedAt = -1
        var list = []
        var used = {}
        var at = 0
        while (total - at > tailMin) {
            var want = arc.at(Math.min(1, (at + midGuess) / total))
            // A song that fits the time left; only if none does, one that is cut at the minute.
            var best = closest(want, used, total - at) || closest(want, used, Infinity)
            if (!best) {
                break
            }
            used[best.id] = true
            var len = Math.min(best.duration, total - at)
            list.push({ song: best, at: at, len: len, cut: len < best.duration })
            at += len
        }
        plan = list
    }

    // The unused song nearest to the wanted energy (mood near the middle) not longer than `maxS`.
    function closest(want, used, maxS) {
        var best = null
        var bestD = Infinity
        for (var i = 0; i < usable.length; i++) {
            var s = usable[i]
            if (used[s.id] || s.duration > maxS) {
                continue
            }
            var d = Math.abs(s.energy - want) + moodWeight * Math.abs((s.valence === undefined ? moodMid : s.valence) - moodMid)
            if (d < bestD) {
                best = s
                bestD = d
            }
        }
        return best
    }

    function go() {
        if (plan.length === 0) {
            return
        }
        clock = Date.now() / 1000
        startedAt = clock
        started = false
        songBefore = songId
        running = true
        app.playList(JSON.stringify(plan.map(function (p) { return p.song.id })), fadeSeconds, "stop")
    }

    function halt() {
        release()
        app.stop()
    }

    // Ends the drive but leaves the music alone: it is idle already, or not ours.
    function release() {
        running = false
        started = false
    }

    // The drive ends when the player goes idle after the plan (its last song played out), when
    // the minute is up (a cut last song), or when a song not in the plan sounds (something else
    // started the music).
    function watch() {
        clock = Date.now() / 1000
        if (!running) {
            return
        }
        // The drive begins when its first song plays, or the song changes to one of the plan.
        if (!started && playingAt >= 0 && (playingAt === 0 || songId !== songBefore)) {
            started = true
        }
        // Only the drive's own cut last song is stopped; other music is not ours to end.
        if (ownSongDone()) {
            halt()
            return
        }
        if (elapsed >= total || driveOver()) {
            release()
        }
    }

    // The player went idle after the plan, or a song not in the plan sounds.
    function driveOver() {
        return started && (songId === "" || playingAt < 0)
    }

    // The minute is up while a song of the plan still plays: the cut last song.
    function ownSongDone() {
        return started && elapsed >= total && !driveOver()
    }

    function nudge(by) {
        if (running) {
            return
        }
        minutes = Math.max(minutesMin, Math.min(minutesMax, minutes + by))
    }

    function clockText(d) {
        return Qt.formatTime(d, "hh:mm")
    }

    function minuteText(seconds) {
        return Math.floor(seconds / 60) + ":" + ("0" + Math.floor(seconds % 60)).slice(-2)
    }

    // A drive keeps the plan it set off with.
    onMinutesChanged: running || build()
    onArcIndexChanged: running || build()
    onUsableChanged: {
        if (running) {
            return
        }
        build()
        if (act === "go" && !running && plan.length > 0) {
            go()
        }
    }
    Component.onCompleted: {
        clock = Date.now() / 1000
        app.loadCatalog(catalogCount)
        build()
        stage.forceActiveFocus()
    }

    Timer {
        interval: page.tickMs
        running: true
        repeat: true
        onTriggered: page.watch()
    }

    ColumnLayout {
        id: stage
        anchors { fill: parent; margins: Kirigami.Units.largeSpacing }
        spacing: Kirigami.Units.largeSpacing
        visible: page.usable.length > 0
        focus: true

        Keys.onPressed: function (e) {
            if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) {
                var by = e.modifiers & Qt.ShiftModifier ? page.keyJumpMin : page.keyStepMin
                page.nudge(e.key === Qt.Key_Left ? -by : by)
            } else if (page.running && e.key !== Qt.Key_Return && e.key !== Qt.Key_Enter) {
                return
            } else if (e.key >= Qt.Key_1 && e.key < Qt.Key_1 + page.arcs.length) {
                page.arcIndex = e.key - Qt.Key_1
            } else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                page.running ? page.halt() : page.go()
            } else {
                return
            }
            e.accepted = true
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label {
                text: page.t("Ankunft ca. ", "Arrival about ") + page.clockText(page.arrival)
                color: KanteStyle.strongTextColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.8)
            }
            QQC2.Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                text: page.plan.length + page.t(" Lieder · ", " songs · ")
                    + (page.cutLast ? page.t("das letzte wird nach der Zeit abgebrochen, nicht ausgeblendet",
                                             "the last one is cut when the time is up, not faded")
                                    : page.t("das letzte spielt zu Ende, danach ist Stille; Überblendungen verkürzen die Fahrt etwas",
                                                 "the last one plays to its end, then silence; transitions shorten the drive a little"))
            }
        }

        // The chart: minutes across, energy up; the arc as a line, a bar per song.
        Item {
            id: chart
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: Kirigami.Units.gridUnit * 8

            readonly property real padLeft: KanteStyle.unit(44)
            readonly property real padBottom: KanteStyle.unit(40)
            readonly property real padTop: KanteStyle.unit(10)
            readonly property real padRight: KanteStyle.unit(14)
            readonly property real plotW: width - padLeft - padRight
            readonly property real plotH: height - padBottom - padTop

            function xOf(seconds) { return padLeft + seconds / page.total * plotW }
            function yOf(energy) { return padTop + (1 - energy) * plotH }
            function stepMin() { return page.minutes <= 30 ? 5 : page.minutes <= 60 ? 10 : 15 }
            function songAtX(x) {
                var s = (x - padLeft) / plotW * page.total
                return page.plan.findIndex(function (p) { return s >= p.at && s < p.at + p.len })
            }

            KanteCanvas {
                id: canvas
                anchors.fill: parent
                repaintOn: [page.plan, page.playingAt, page.pointedAt, page.elapsed, page.running]

                onPaint: {
                    var g = getContext("2d")
                    g.clearRect(0, 0, width, height)
                    var small = Math.max(11, Kirigami.Units.gridUnit * 0.7)
                    g.font = small + "px sans-serif"
                    g.lineWidth = KanteStyle.lineWidth

                    // Grid and axes labels.
                    g.strokeStyle = KanteStyle.ruleColor
                    g.fillStyle = KanteStyle.mutedTextColor
                    g.textAlign = "right"
                    for (var i = 0; i <= 4; i++) {
                        var y = chart.yOf(i / 4)
                        g.beginPath()
                        g.moveTo(chart.padLeft, y)
                        g.lineTo(chart.padLeft + chart.plotW, y)
                        g.stroke()
                        g.fillText((i / 4).toFixed(2), chart.padLeft - 6, y + small * 0.35)
                    }
                    g.textAlign = "center"
                    for (var m = 0; m <= page.minutes; m += chart.stepMin()) {
                        g.fillText(m, chart.xOf(m * 60), chart.padTop + chart.plotH + small * 1.3)
                    }
                    g.fillText(page.t("Minuten", "Minutes"), chart.padLeft + chart.plotW / 2, height - 4)
                    g.save()
                    g.translate(small, chart.padTop + chart.plotH / 2)
                    g.rotate(-Math.PI / 2)
                    g.fillText(page.t("Energie", "Energy"), 0, 0)
                    g.restore()

                    // One bar per song.
                    page.plan.forEach(function (p, n) {
                        var x = chart.xOf(p.at)
                        var w = Math.max(1, p.len / page.total * chart.plotW - 2)
                        var top = chart.yOf(p.song.energy)
                        var live = n === page.playingAt
                        g.fillStyle = live ? KanteStyle.accentColor : KanteStyle.dataColor(0)
                        g.globalAlpha = live ? 1 : (n === page.pointedAt ? 0.9 : 0.6)
                        g.fillRect(x, top, w, chart.yOf(0) - top)
                        g.globalAlpha = 1
                        if (p.cut) {
                            g.strokeStyle = KanteStyle.negativeTextColor
                            g.setLineDash([4, 3])
                            g.strokeRect(x, top, w, chart.yOf(0) - top)
                            g.setLineDash([])
                        }
                        if (w < small * 3) {
                            return
                        }
                        g.save()
                        g.beginPath()
                        g.rect(x, chart.padTop, w, chart.plotH)
                        g.clip()
                        g.fillStyle = live ? KanteStyle.accentForegroundColor : KanteStyle.strongTextColor
                        g.textAlign = "left"
                        g.fillText(p.song.title, x + 4, chart.yOf(0) - 5)
                        g.restore()
                    })

                    // The arc.
                    g.strokeStyle = KanteStyle.dataColor(1)
                    g.lineWidth = KanteStyle.lineWidth * 2
                    g.setLineDash([6, 4])
                    g.beginPath()
                    for (var k = 0; k <= 60; k++) {
                        var f = k / 60
                        var px = chart.xOf(f * page.total)
                        var py = chart.yOf(page.arc.at(f))
                        k === 0 ? g.moveTo(px, py) : g.lineTo(px, py)
                    }
                    g.stroke()
                    g.setLineDash([])

                    // Now.
                    if (page.running) {
                        var nx = chart.xOf(page.elapsed)
                        g.strokeStyle = KanteStyle.textColor
                        g.lineWidth = KanteStyle.lineWidth * 2
                        g.beginPath()
                        g.moveTo(nx, chart.padTop)
                        g.lineTo(nx, chart.padTop + chart.plotH)
                        g.stroke()
                    }
                }
            }

            MouseArea {
                id: touch
                anchors.fill: parent
                hoverEnabled: true
                onPositionChanged: function (m) { page.pointedAt = chart.songAtX(m.x) }
                onExited: page.pointedAt = -1
            }

            KanteHoverTip {
                target: touch
                text: page.pointedAt < 0 ? "" : page.plan[page.pointedAt].song.title + " · "
                    + page.plan[page.pointedAt].song.artist + "\n"
                    + page.t("ab ", "from ") + page.minuteText(page.plan[page.pointedAt].at) + ", "
                    + page.minuteText(page.plan[page.pointedAt].len) + " min, "
                    + page.t("Energie ", "energy ") + page.plan[page.pointedAt].song.energy.toFixed(2)
                    + (page.plan[page.pointedAt].cut ? page.t(" (gekappt)", " (cut)") : "")
            }
        }

        KanteLegend {
            Layout.fillWidth: true
            model: [
                { color: KanteStyle.dataColor(1), marker: "line", text: page.t("Bogen: gewünschte Energie", "Arc: wanted energy") },
                { color: KanteStyle.dataColor(0), text: page.t("Balken: ein Lied, so breit wie lang, so hoch wie seine Energie", "Bar: one song, as wide as it is long, as high as its energy") },
                { color: KanteStyle.accentColor, text: page.t("das spielende Lied", "the song playing") },
                { color: KanteStyle.negativeTextColor, marker: "ring", text: page.t("gestrichelt: gekappt", "dashed: cut") },
                { color: KanteStyle.textColor, marker: "line", text: page.t("Linie: jetzt", "Line: now") }
            ]
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label { text: page.t("Fahrzeit", "Journey") }
            QQC2.Slider {
                id: slider
                enabled: !page.running
                Layout.fillWidth: true
                from: page.minutesMin
                to: page.minutesMax
                stepSize: 1
                snapMode: QQC2.Slider.SnapAlways
                value: page.minutes
                onMoved: page.minutes = Math.round(value)
                Accessible.name: page.t("Fahrzeit in Minuten", "Journey time in minutes")
            }
            QQC2.Label {
                Layout.preferredWidth: Kirigami.Units.gridUnit * 4
                text: page.minutes + " min"
                font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, true)
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label { text: page.t("Bogen", "Arc") }
            KanteSegmented {
                enabled: !page.running
                model: page.arcs.map(function (a) { return page.t(a.de, a.en) })
                currentIndex: page.arcIndex
                onActivated: function (index) {
                    page.arcIndex = index
                    stage.forceActiveFocus()
                }
            }
            Item { Layout.fillWidth: true }
            QQC2.Label {
                visible: page.running
                color: KanteStyle.mutedTextColor
                text: page.minuteText(page.elapsed) + " / " + page.minuteText(page.total)
                font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize)
            }
            KanteButton {
                text: page.running ? page.t("Anhalten", "Stop") : page.t("Losfahren", "Set off")
                emphasis: page.running ? KanteButton.Emphasis.Normal : KanteButton.Emphasis.Primary
                enabled: page.plan.length > 0
                onClicked: {
                    page.running ? page.halt() : page.go()
                    stage.forceActiveFocus()
                }
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.usable.length === 0
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: page.app.busy !== "" ? page.t("Lade die Sammlung", "Loading the library")
                : page.t("Kein Bogen zu legen", "No arc to lay")
            text: page.app.busy !== "" ? ""
                : !page.app.muse
                    ? page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Energie noch Stimmung.",
                             "AudioMuse-AI is missing: without analysis klang knows neither energy nor mood.")
                    : page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        }
    }
}
