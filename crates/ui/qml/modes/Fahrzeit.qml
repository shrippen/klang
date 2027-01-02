import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "../lang.js" as Lang
import ".."
import "labels.js" as Labels
import "../time.js" as Time
import "../tempo.js" as Tempo

// Fahrzeit: the person says how long the way is and what shape the energy should take; the
// player lays songs along that arc so that their lengths add up to the time.
//
//   energy 1 |        ,-'''-.            line: the arc (dashed)
//            |   ,.--'  ▐█▌   '-.        bar:  one song, as wide as it is long and
//            |  ▐█▌ ▐█▌ ▐█▌ ▐█▌ ▐█▌              as high as its energy
//          0 +----------|---------> min  |:   "now", moves with the playing song
//
// The page owns the arcs and the picture; the player picks the songs (`fillPlan`: for every
// point in time the unused song nearest the arc by energy, mood near the middle breaking
// ties; one that fits the time left first). The page plays the plan with `playList` and
// after = "stop".
// The end: a last song that fits plays to its own end and the player goes idle (status.song
// empty after the last song of the plan); the drive ends then. A last song that is longer
// than the rest is cut: the page calls `stop()` once the planned song time is played, a hard
// stop (the player has no fade-out of a stop). At another tempo on the way that comes sooner
// or later than the minute, and the arrival shown moves with it.
//
// Screenshot hook (demo build only, window.arg): --act go  starts the journey (34 min, wave).
ModePage {
    id: page
    byPointer: true

    title: t("Fahrzeit", "Journey time")
    thought: t(
        "Du sagst nicht, was du hören willst, sondern wie lange du unterwegs bist. Klang legt einen Bogen aus Liedern, der an der Haustür endet.",
        "You do not say what you want to hear, but how long you are on the way. Klang lays an arc of songs that ends at your front door.")
    needs: t(
        "Länge, Energie und Stimmung je Lied aus AudioMuse-AI. Nach dem letzten Lied ist Stille. Passt es nicht mehr ganz, endet es am Ziel hart, ohne Ausblenden. Überblendungen zwischen den Liedern verkürzen die Fahrt etwas.",
        "Length, energy and mood per song from AudioMuse-AI. After the last song there is silence. If it no longer fits, it is cut hard on arrival, without a fade. Transitions between songs shorten the drive a little.")

    // The arcs: energy 0..1 over the journey 0..1.
    readonly property var arcs: [
        { id: "rise", de: "Aufstieg", en: "Rise", at: function (f) { return 0.2 + 0.7 * f } },
        { id: "wave", de: "Welle", en: "Wave", at: function (f) { return 0.5 + 0.35 * Math.sin(f * 2 * Math.PI - Math.PI / 2) } },
        { id: "plateau", de: "Plateau", en: "Plateau", at: function (f) { return 0.65 } },
        { id: "fall", de: "Abstieg", en: "Fall", at: function (f) { return 0.85 - 0.65 * f } }
    ]
    // A song in the chart and the one playing: two of Kante's data series, apart in any theme.
    readonly property color songColor: KanteStyle.dataColor(0)
    readonly property color liveColor: KanteStyle.dataColor(1)
    readonly property color arcColor: KanteStyle.dataColor(2)
    readonly property int minutesMin: 10
    readonly property int minutesMax: 90
    readonly property int minutesStart: 34
    readonly property int catalogCount: 300
    readonly property real fadeSeconds: 6
    // How many points of the arc the player gets.
    readonly property int arcPoints: 21
    readonly property int tickMs: 500
    // How far the arrival may drift, in seconds, before the page shows another one: the
    // position comes late by a little, and by another little each time.
    readonly property real settleSeconds: 1
    readonly property int keyStepMin: 1
    readonly property int keyJumpMin: 10
    readonly property string act: window ? window.arg("--act", "") : ""

    readonly property var songs: app && load.phase === "ok" ? JSON.parse(app.catalog) : []
    readonly property var usable: songs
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
    // The furthest place of the plan a song has played at: an empty moment before the last
    // song (one that cannot be played) does not end the drive.
    property int furthest: -1

    readonly property real total: minutes * 60
    readonly property var arc: arcs[arcIndex]
    readonly property int playingAt: plan.findIndex(function (p) { return p.song.id === songId })
    readonly property bool cutLast: plan.length > 0 && plan[plan.length - 1].cut
    // The drive is measured in song time only: `goal` song seconds, fixed on setting off. What
    // the page shows is that rest at the present tempo plus the time already gone by.
    //
    //   real:  |-- passed (clock) --|-- (goal - driven) / ratio --|
    //   song:  0 ------------- driven ------------------------- goal
    readonly property real ratio: Tempo.ratio(status)
    // The ratio the plan was made with.
    property real pace: 1
    // Until then the ratio's first reading is no change.
    property bool made: false
    readonly property real goal: total * pace
    // Song seconds of the plan played, and when a song of the plan was last heard.
    property real reached: 0
    property real heardAt: 0
    readonly property bool heard: started && playingAt >= 0
    // Where the playing song is in the plan, in song seconds.
    readonly property real songAt: playingAt < 0 ? 0
        : plan[playingAt].at + Math.min(plan[playingAt].len, Number(status.position || 0))
    // Read together with the clock, at each look (`sample`): the song seconds driven, the
    // real second the drive ends at, and the ratio that end was reckoned with.
    property real driven: 0
    property real held: 0
    property real heldRatio: 1
    // By plan index, the real second each song heard so far began at.
    property var starts: []
    readonly property real passed: running ? Math.max(0, clock - startedAt) : 0
    // The song second at which the plan's last song ends.
    readonly property real songEnd: plan.length === 0 ? goal : plan[plan.length - 1].at + plan[plan.length - 1].len
    // Real seconds: how far into the journey, where the songs end, how long the chart is.
    readonly property real elapsed: passed
    readonly property real planEnd: realAt(songEnd)
    readonly property real span: running ? held : total
    readonly property date arrival: new Date(((running ? startedAt : clock) + planEnd) * 1000)

    // The journey's second at which the song second `at` of the plan is heard. To come: back
    // from the end. Driven: between the beginnings of the songs heard.
    //
    //   song:  0 ----- starts[n] ----- driven ----------- goal
    //   real:  noted as it happened    passed             span
    function realAt(at) {
        if (at >= driven) {
            return span - (goal - at) / (running ? heldRatio : pace)
        }
        var from = [0, 0]
        var to = [driven, passed]
        for (var n = 0; n < plan.length; n++) {
            if (starts[n] === undefined || plan[n].at >= driven) {
                continue
            }
            if (plan[n].at > at) {
                to = [plan[n].at, starts[n]]
                break
            }
            from = [plan[n].at, starts[n]]
        }
        return from[1] + (at - from[0]) / (to[0] - from[0]) * (to[1] - from[1])
    }

    // One look at the drive: clock and position are of the same moment.
    function sample() {
        driven = heard ? songAt : reached + Math.max(0, clock - heardAt) * ratio
        if (heard && starts[playingAt] === undefined) {
            var noted = starts.slice()
            noted[playingAt] = Math.max(0, passed - (songAt - plan[playingAt].at) / ratio)
            starts = noted
        }
        var end = passed + (goal - driven) / ratio
        if (ratio !== heldRatio || Math.abs(end - held) > settleSeconds) {
            held = end
            heldRatio = ratio
        }
    }

    // Whether the song `id` is the drive's: its first one, or another than the one playing
    // when it set off.
    function begins(id) {
        var at = plan.findIndex(function (p) { return p.song.id === id })
        return at === 0 || (at > 0 && id !== songBefore)
    }

    // A drive keeps its plan. Before its first song plays it is made anew: a mode opened in
    // silence learns the tempo only once music plays.
    function repace() {
        // Read from the status itself: the next look at the clock may not have seen the song.
        var sounding = JSON.parse(app.status).song
        if (running && (started || (sounding && begins(sounding.id)))) {
            return
        }
        pace = ratio
        build()
        if (running) {
            play()
        }
    }

    function play() {
        app.playList(JSON.stringify(plan.map(function (p) { return p.song.id })), fadeSeconds, "stop")
    }

    // The plan: the player's songs along the arc, each used once, the last one cut to the time.
    function build() {
        pointedAt = -1
        // No songs shown, no plan: the player may still hold a catalog from before, whose
        // songs this page does not know.
        if (songs.length === 0) {
            plan = []
            return
        }
        var points = []
        for (var i = 0; i < arcPoints; i++) {
            points.push(arc.at(i / (arcPoints - 1)))
        }
        var byId = {}
        songs.forEach(function (s) { byId[s.id] = s })
        plan = JSON.parse(app.fillPlan(goal, JSON.stringify(points))).map(function (p) {
            return { song: byId[p.id], at: p.at, len: p.len, cut: p.cut }
        })
    }

    function go() {
        if (plan.length === 0) {
            return
        }
        clock = Date.now() / 1000
        startedAt = clock
        started = false
        songBefore = songId
        furthest = -1
        reached = 0
        heardAt = clock
        driven = 0
        held = total
        heldRatio = pace
        starts = []
        running = true
        play()
    }

    function halt() {
        release()
        app.stop()
    }

    // Ends the drive but leaves the music alone: it is idle already, or not ours.
    function release() {
        running = false
        started = false
        if (pace !== ratio) {
            repace()
        }
    }

    // The drive ends when the player goes idle after the plan (its last song played out), when
    // its song time is up (a cut last song), or when a song not in the plan sounds (something else
    // started the music).
    function watch() {
        clock = Date.now() / 1000
        if (!running) {
            return
        }
        // The drive begins when its first song plays, or the song changes to one of the plan.
        if (!started && begins(songId)) {
            started = true
        }
        if (heard) {
            furthest = Math.max(furthest, playingAt)
            reached = songAt
            heardAt = clock
        }
        sample()
        // Only the drive's own cut last song is stopped; other music is not ours to end.
        if (ownSongDone()) {
            halt()
            return
        }
        if (driven >= goal || driveOver()) {
            release()
        }
    }

    // The player went idle after the last song of the plan, or a song not in the plan sounds.
    function driveOver() {
        if (!started) {
            return false
        }
        if (songId === "") {
            return furthest >= plan.length - 1
        }
        return playingAt < 0
    }

    // The cut last song has reached its planned end. A last song that fits plays to
    // its end by itself: stopping it at its length would cut up to a second off.
    function ownSongDone() {
        return started && cutLast && driven >= songEnd && !driveOver()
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

    onRatioChanged: made && repace()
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
        pace = ratio
        made = true
        clock = Date.now() / 1000
        load.request = app.loadCatalog(catalogCount)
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
        anchors { fill: parent; margins: page.margin; topMargin: page.headRoom }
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
                textFormat: Text.PlainText
                text: page.t("Ankunft ca. ", "Arrival about ") + page.clockText(page.arrival)
                color: KanteStyle.strongTextColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.8)
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                text: Lang.count(page.plan.length, page.t("Lied", "song"), page.t("Lieder", "songs")) + " · "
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

            readonly property real padLeft: KanteStyle.unit(58)
            readonly property real padBottom: KanteStyle.unit(40)
            readonly property real padTop: KanteStyle.unit(10)
            readonly property real padRight: KanteStyle.unit(14)
            readonly property real plotW: width - padLeft - padRight
            readonly property real plotH: height - padBottom - padTop

            function xOf(seconds) { return padLeft + seconds / page.span * plotW }
            function yOf(energy) { return padTop + (1 - energy) * plotH }
            function stepMin() { return page.span <= 30 * 60 ? 5 : page.span <= 60 * 60 ? 10 : 15 }
            function songAtX(x) {
                var s = (x - padLeft) / plotW * page.span
                return page.plan.findIndex(function (p) { return s >= page.realAt(p.at) && s < page.realAt(p.at + p.len) })
            }

            KanteCanvas {
                id: canvas
                anchors.fill: parent
                repaintOn: [page.plan, page.span, page.driven, page.starts, page.playingAt, page.pointedAt, page.elapsed, page.running]

                // Grid and axes labels; `small` is the font's size in px.
                function drawAxes(g, small) {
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
                    for (var m = 0; m * 60 <= page.span; m += chart.stepMin()) {
                        g.fillText(m, chart.xOf(m * 60), chart.padTop + chart.plotH + small * 1.3)
                    }
                    g.fillText(page.t("Minuten", "Minutes"), chart.padLeft + chart.plotW / 2, height - 4)
                    g.save()
                    g.translate(small, chart.padTop + chart.plotH / 2)
                    g.rotate(-Math.PI / 2)
                    g.fillText(page.t("Energie", "Energy"), 0, 0)
                    g.restore()
                }

                // One bar per song.
                function drawBars(g, small) {
                    page.plan.forEach(function (p, n) {
                        var x = chart.xOf(page.realAt(p.at))
                        var w = Math.max(1, chart.xOf(page.realAt(p.at + p.len)) - x - 2)
                        var top = chart.yOf(p.song.energy)
                        var live = n === page.playingAt
                        g.fillStyle = live ? page.liveColor : page.songColor
                        g.globalAlpha = live ? 1 : (n === page.pointedAt ? 0.9 : 0.6)
                        g.fillRect(x, top, w, chart.yOf(0) - top)
                        g.globalAlpha = 1
                        if (p.cut) {
                            g.strokeStyle = KanteStyle.negativeTextColor
                            g.setLineDash([4, 3])
                            g.strokeRect(x, top, w, chart.yOf(0) - top)
                            g.setLineDash([])
                        }
                        var room = w - 8
                        if (w < small * 3) {
                            return
                        }
                        g.save()
                        g.beginPath()
                        g.rect(x, chart.padTop, w, chart.plotH)
                        g.clip()
                        g.fillStyle = live ? KanteStyle.inkOn(page.liveColor) : KanteStyle.strongTextColor
                        g.textAlign = "left"
                        g.fillText(Labels.shorten(g, p.song.title, room), x + 4, chart.yOf(0) - 5)
                        g.restore()
                    })
                }

                function drawArc(g) {
                    g.strokeStyle = page.arcColor
                    g.lineWidth = KanteStyle.lineWidth * 2
                    g.setLineDash([6, 4])
                    g.beginPath()
                    for (var k = 0; k <= 60; k++) {
                        var f = k / 60
                        var px = chart.xOf(page.realAt(f * page.goal))
                        var py = chart.yOf(page.arc.at(f))
                        k === 0 ? g.moveTo(px, py) : g.lineTo(px, py)
                    }
                    g.stroke()
                    g.setLineDash([])
                }

                function drawNow(g) {
                    if (!page.running) {
                        return
                    }
                    var nx = chart.xOf(page.elapsed)
                    g.strokeStyle = KanteStyle.textColor
                    g.lineWidth = KanteStyle.lineWidth * 2
                    g.beginPath()
                    g.moveTo(nx, chart.padTop)
                    g.lineTo(nx, chart.padTop + chart.plotH)
                    g.stroke()
                }

                onPaint: {
                    var g = getContext("2d")
                    g.clearRect(0, 0, width, height)
                    var small = Math.max(11, Kirigami.Units.gridUnit * 0.7)
                    g.font = small + "px sans-serif"
                    g.lineWidth = KanteStyle.lineWidth

                    drawAxes(g, small)
                    drawBars(g, small)
                    drawArc(g)
                    drawNow(g)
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
                    + page.t("ab ", "from ") + Time.clock(page.realAt(page.plan[page.pointedAt].at)) + ", "
                    + Time.clock(page.realAt(page.plan[page.pointedAt].at + page.plan[page.pointedAt].len)
                                 - page.realAt(page.plan[page.pointedAt].at)) + " min, "
                    + page.t("Energie ", "energy ") + page.plan[page.pointedAt].song.energy.toFixed(2)
                    + (page.plan[page.pointedAt].cut ? page.t(" (gekappt)", " (cut)") : "")
            }
        }

        KanteLegend {
            Layout.fillWidth: true
            model: [
                { color: page.arcColor, marker: "line", text: page.t("Bogen: gewünschte Energie", "Arc: wanted energy") },
                { color: page.songColor, text: page.t("Balken: ein Lied, so breit wie lang, so hoch wie seine Energie", "Bar: one song, as wide as it is long, as high as its energy") },
                { color: page.liveColor, text: page.t("das spielende Lied", "the song playing") },
                { color: KanteStyle.negativeTextColor, marker: "ring", text: page.t("gestrichelt: gekappt", "dashed: cut") },
                { color: KanteStyle.textColor, marker: "line", text: page.t("Linie: jetzt", "Line: now") }
            ]
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label { textFormat: Text.PlainText; text: page.t("Fahrzeit", "Journey") }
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
                textFormat: Text.PlainText
                Layout.preferredWidth: Kirigami.Units.gridUnit * 4
                text: page.minutes + " min"
                font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize, true)
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label { textFormat: Text.PlainText; text: page.t("Bogen", "Arc") }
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
                textFormat: Text.PlainText
                visible: page.running
                color: KanteStyle.mutedTextColor
                text: Time.clock(page.elapsed) + " / " + Time.clock(page.span)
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

    LoadState {
        id: load
        app: page.app
        z: 1
        needsMuse: true
        blank: page.usable.length === 0
        loadingTitle: page.t("Lade die Sammlung", "Loading the library")
        emptyTitle: page.t("Kein Bogen zu legen", "No arc to lay")
        emptyText: page.t("Die Sammlung ist noch leer oder nicht analysiert.", "The library is empty or not analysed yet.")
        museText: page.t("AudioMuse-AI fehlt: ohne Analyse kennt klang weder Energie noch Stimmung.",
                         "AudioMuse-AI is missing: without analysis klang knows neither energy nor mood.")
    }
}
