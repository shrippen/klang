import QtQuick
import QtCore
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Feuer: an album is a log. Tap one on the woodpile to put it on the fire (three at most).
// The lowest log burns: its songs play in order, then the next log's. The fire's size follows
// the fuel left and the music's level. A burned album is ash until tomorrow; with nothing
// burning there is silence and embers.
//
// Screenshot hook (demo build only, window.arg): --act light  puts two albums in the fire.
ModePage {
    id: page

    title: t("Feuer", "Fire")
    thought: t("Musik hören war einmal ein Anlass: Man legte etwas auf und setzte sich dazu. Ein Feuer kennt keine Warteschlange von 800 Titeln. Es brennt, solange man nachlegt, und wer es ausgehen lässt, hat Stille. Was verbrannt ist, kommt heute nicht wieder.",
               "Listening to music used to be an occasion: you put something on and sat down with it. A fire has no queue of 800 songs. It burns as long as you add to it, and whoever lets it die has silence. What has burned does not come back today.")
    needs: t("Alben und ihre Spieldauer aus Navidrome; mehr nicht.", "Albums and their running time from Navidrome; nothing more.")

    readonly property int pileCount: 30
    readonly property int maxLogs: 3
    readonly property real fullFuelS: 1800 // fuel (seconds) at which the fire burns at full size
    readonly property real minHeat: 0.18 // a fire with any fuel is never smaller than this
    readonly property int noteMs: 4000
    readonly property int frameMs: 33
    readonly property int secondsPerMinute: 60
    readonly property real maxFrameS: 0.1
    readonly property int sparksPerBeat: 3
    readonly property int actLogs: 2

    // The logs in the fire, lowest first: {id, name, artist, duration}. The queue is what plays:
    // {id, album, duration} for every song still to come, the current one first.
    property var burning: []
    property var queue: []
    property bool seen: false
    property var pile: []
    property var ash: ({})
    property string note: ""
    property bool acted: false

    readonly property real fuelS: fuel()
    readonly property real heat: burning.length > 0 ? Math.max(minHeat, Math.min(1, fuelS / fullFuelS)) : 0
    readonly property int ashCount: Object.keys(ash).length

    function today() {
        var d = new Date()
        var pad = function (n) { return (n < 10 ? "0" : "") + n }
        return d.getFullYear() + "-" + pad(d.getMonth() + 1) + "-" + pad(d.getDate())
    }

    function remainingOf(albumId) {
        var sum = 0
        queue.forEach(function (s, i) {
            if (s.album === albumId) {
                sum += i === 0 && seen && status.length ? Math.max(0, status.length - status.position) : s.duration
            }
        })
        return sum
    }

    function fuel() {
        var sum = 0
        burning.forEach(function (log) { sum += remainingOf(log.id) })
        return sum
    }

    function stateOf(id) {
        if (ash[id]) {
            return "ash"
        }
        return burning.some(function (log) { return log.id === id }) ? "burning" : "wood"
    }

    function load() {
        pile = JSON.parse(app.shelf).filter(function (a) { return a.songs.length > 0 })
        applyAct()
    }

    function burnOut(id) {
        var next = Object.assign({}, ash)
        next[id] = true
        ash = next
        keep.day = today()
        keep.ids = JSON.stringify(Object.keys(next))
    }

    function feed(album) {
        if (stateOf(album.id) !== "wood") {
            return
        }
        if (burning.length >= maxLogs) {
            note = t("Mehr passt nicht hinein. Warte, bis etwas heruntergebrannt ist.", "No more fits. Wait until something has burned down.")
            noteTimer.restart()
            return
        }
        burning = burning.concat([{ id: album.id, name: album.name, artist: album.artist, duration: album.duration }])

        var songs = album.songs.map(function (s) { return { id: s.id, album: album.id, duration: s.duration } })
        var at = song ? queue.findIndex(function (s) { return s.id === song.id }) : -1
        queue = queue.concat(songs)
        // A log laid on a burning fire waits its turn; the song burning now goes on.
        if (at >= 0) {
            app.queueList(JSON.stringify(queue.slice(at + 1).map(function (s) { return s.id })))
            return
        }
        seen = false
        app.playList(JSON.stringify(queue.map(function (s) { return s.id })), 0)
    }

    // Follows the player: logs whose songs are all played are ash; the last one out leaves silence.
    function tend() {
        if (burning.length === 0 || !seen && !song) {
            return
        }
        var at = song ? queue.findIndex(function (s) { return s.id === song.id }) : -1
        if (at < 0) {
            if (seen) {
                finish()
            }
            return
        }
        seen = true
        if (at > 0) {
            queue = queue.slice(at)
        }
        var alive = {}
        queue.forEach(function (s) { alive[s.album] = true })
        var gone = burning.filter(function (log) { return !alive[log.id] })
        gone.forEach(function (log) { burnOut(log.id) })
        if (gone.length > 0) {
            burning = burning.filter(function (log) { return alive[log.id] })
        }
    }

    function finish() {
        burning.forEach(function (log) { burnOut(log.id) })
        burning = []
        queue = []
        seen = false
    }

    function applyAct() {
        if (acted || pile.length === 0 || window.arg("--act", "") !== "light") {
            return
        }
        acted = true
        var fresh = pile.filter(function (a) { return stateOf(a.id) === "wood" })
        fresh.slice(0, actLogs).forEach(function (a) { feed(a) })
    }

    Component.onCompleted: {
        if (keep.day === today()) {
            var ids = JSON.parse(keep.ids)
            var restored = {}
            ids.forEach(function (id) { restored[id] = true })
            ash = restored
        }
        app.loadShelf("random", pileCount)
    }

    onStatusChanged: tend()

    Connections {
        target: page.app
        function onShelfChanged() { page.load() }
        function onBeatsChanged() { flames.burst = page.sparksPerBeat }
    }

    // What has burned today; a new day starts with a full pile.
    Settings {
        id: keep
        category: "feuer"
        property string day: ""
        property string ids: "[]"
    }

    Timer { id: noteTimer; interval: page.noteMs; onTriggered: page.note = "" }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The fire.
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true

            Canvas {
                id: flames
                anchors.fill: parent
                property var sparks: []
                property real last: Date.now()
                property int burst: 0
                renderTarget: Canvas.Image

                Timer {
                    interval: page.frameMs
                    running: true
                    repeat: true
                    onTriggered: flames.requestPaint()
                }

                onPaint: draw()

                function glow(c, level) {
                    return KanteStyle.tint(c, level)
                }

                // Flames: sparks rise, shrink and cool from yellow through orange to red.
                function draw() {
                    var c = getContext("2d")
                    var now = Date.now()
                    var dt = Math.min(page.maxFrameS, (now - last) / 1000)
                    last = now
                    c.clearRect(0, 0, width, height)

                    var floorY = height * 0.74
                    var cx = width / 2
                    var reach = Math.min(width, height)
                    var level = Math.min(1, page.app.level * 2)
                    var heat = page.heat

                    lightFloor(c, cx, floorY, reach, heat)
                    drawLogs(c, cx, floorY, reach)
                    spawn(cx, floorY, reach, heat, level)
                    burnSparks(c, dt, now, reach)
                    drawEmbers(c, cx, floorY, reach, now)
                    drawAsh(c, cx, floorY, reach)
                }

                function lightFloor(c, cx, floorY, reach, heat) {
                    var g = c.createRadialGradient(cx, floorY, 0, cx, floorY, reach * (0.25 + heat * 0.6))
                    g.addColorStop(0, glow(KanteStyle.stageLabelColor("orange"), 0.1 + heat * 0.3))
                    g.addColorStop(1, glow(KanteStyle.stageLabelColor("orange"), 0))
                    c.fillStyle = g
                    c.fillRect(0, 0, width, height)
                }

                // The logs in the fire shrink as their songs are played; the lowest glows.
                function drawLogs(c, cx, floorY, reach) {
                    var logW = reach * 0.3
                    var logH = reach * 0.03
                    page.burning.forEach(function (log, i) {
                        var left = log.duration > 0 ? page.remainingOf(log.id) / log.duration : 1
                        c.save()
                        c.translate(cx, floorY - i * logH * 1.1)
                        c.rotate((i - 1) * 0.35)
                        c.fillStyle = i === 0 ? glow(KanteStyle.stageLabelColor("red"), 0.6) : glow(KanteStyle.stageTextColor, 0.2)
                        var len = logW * Math.max(0.25, Math.min(1, left))
                        c.fillRect(-len / 2, -logH / 2, len, logH)
                        c.restore()
                    })
                }

                function spawn(cx, floorY, reach, heat, level) {
                    var born = page.burning.length > 0 ? Math.round(1 + heat * 4 * (0.5 + level)) + burst : 0
                    burst = 0
                    for (var i = 0; i < born; i++) {
                        sparks.push({
                            x: cx + (Math.random() - 0.5) * reach * 0.25,
                            y: floorY - reach * 0.01,
                            vx: (Math.random() - 0.5) * reach * 0.05,
                            vy: -reach * (0.1 + Math.random() * 0.35 * (0.4 + heat)),
                            life: 1,
                            size: reach * (0.008 + Math.random() * 0.028)
                        })
                    }
                }

                function burnSparks(c, dt, now, reach) {
                    c.globalCompositeOperation = "lighter"
                    var young = KanteStyle.stageLabelColor("yellow")
                    var middle = KanteStyle.stageLabelColor("orange")
                    var old = KanteStyle.stageLabelColor("red")
                    for (var i = sparks.length - 1; i >= 0; i--) {
                        var s = sparks[i]
                        s.life -= dt * 1.1
                        if (s.life <= 0) {
                            sparks.splice(i, 1)
                            continue
                        }
                        s.x += (s.vx + Math.sin(now / 200 + s.y * 0.04) * reach * 0.04) * dt
                        s.y += s.vy * dt
                        c.fillStyle = glow(s.life > 0.6 ? young : (s.life > 0.3 ? middle : old), s.life * 0.3)
                        c.beginPath()
                        c.arc(s.x, s.y, s.size * s.life, 0, 2 * Math.PI)
                        c.fill()
                    }
                    c.globalCompositeOperation = "source-over"
                }

                // Nothing burns: a few embers flicker over the ash.
                function drawEmbers(c, cx, floorY, reach, now) {
                    if (page.burning.length > 0 || page.ashCount === 0) {
                        return
                    }
                    var size = reach * 0.012
                    for (var i = 0; i < 7; i++) {
                        var flicker = 0.35 + 0.35 * Math.sin(now / 400 + i * 2.1)
                        c.fillStyle = glow(KanteStyle.stageLabelColor("orange"), 0.4 + flicker)
                        c.fillRect(cx + (i - 3) * reach * 0.035, floorY - size * (1 + i % 2), size, size)
                    }
                }

                // One grey mound per album burned today.
                function drawAsh(c, cx, floorY, reach) {
                    c.fillStyle = glow(KanteStyle.mutedTextColor, 0.7)
                    var n = page.ashCount
                    for (var i = 0; i < n; i++) {
                        var row = Math.min(n - Math.floor(i / 8) * 8, 8)
                        var x = cx + ((i % 8) - (row - 1) / 2) * reach * 0.08 - reach * 0.025
                        var y = floorY + reach * 0.04 + Math.floor(i / 8) * reach * 0.02
                        c.fillRect(x, y, reach * 0.05, reach * 0.012)
                    }
                }
            }

            // What burns now.
            ColumnLayout {
                anchors { top: parent.top; left: parent.left; right: parent.right; margins: Kirigami.Units.largeSpacing }
                spacing: Kirigami.Units.smallSpacing / 2

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: KanteStyle.caps(page.burning.length > 0 && page.song ? page.song.title
                        : page.burning.length > 0 ? ""
                        : page.ashCount > 0 ? page.t("Nur noch Glut", "Only embers left")
                        : page.t("Das Feuer ist aus", "The fire is out"), font)
                    color: KanteStyle.stageTextColor
                    font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.8)
                }
                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    opacity: KanteStyle.dimOpacity + 0.2
                    color: KanteStyle.stageTextColor
                    font: Kirigami.Theme.defaultFont
                    text: page.note !== "" ? page.note
                        : page.burning.length > 0 && page.song
                            ? page.song.artist + " · " + page.song.album + " · "
                              + page.t("brennt noch ", "burns for ") + Math.ceil(page.fuelS / page.secondsPerMinute) + " min"
                        : page.ashCount > 0 ? page.t("Es wird still. Leg nach, oder lass den Abend enden.", "It goes quiet. Add a log, or let the evening end.")
                        : page.t("Leg ein Album auf. Es brennt einmal, dann ist es Asche bis morgen.", "Put an album on. It burns once, then it is ash until tomorrow.")
                }
            }
        }

        // The woodpile.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            KanteSectionLabel {
                Layout.fillWidth: true
                text: page.t("Holzstapel für heute Abend", "Woodpile for tonight") + " · " + page.ashCount + " " + page.t("verbrannt", "burned")
            }

            ListView {
                id: logs
                Layout.fillWidth: true
                Layout.preferredHeight: KanteStyle.unit(72)
                orientation: ListView.Horizontal
                spacing: Kirigami.Units.smallSpacing
                clip: true
                model: page.pile
                boundsBehavior: Flickable.StopAtBounds
                delegate: Log {}
            }

            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: KanteStyle.cardColor, text: page.t("Scheit: ein Album, tippen legt es ins Feuer", "Log: an album, tap puts it on the fire") },
                    { color: KanteStyle.labelColor("orange"), text: page.t("brennt (höchstens drei)", "burning (three at most)") },
                    { color: KanteStyle.mutedTextColor, text: page.t("Asche bis morgen", "ash until tomorrow") }
                ]
            }
        }
    }

    component Log: FocusScope {
        id: log
        required property var modelData
        readonly property string phase: page.stateOf(modelData.id)
        readonly property bool free: phase === "wood"

        width: Math.max(KanteStyle.unit(150), Math.min(KanteStyle.unit(220), body.implicitWidth + KanteStyle.unit(24)))
        height: logs.height
        activeFocusOnTab: free
        Keys.onReturnPressed: page.feed(modelData)
        Keys.onSpacePressed: page.feed(modelData)
        Accessible.role: Accessible.Button
        Accessible.name: modelData.name

        KanteCard {
            anchors.fill: parent
            color: log.free ? KanteStyle.cardColor : KanteStyle.sunkenColor
            barColor: log.phase === "burning" ? KanteStyle.labelColor("orange") : "transparent"
            borderColor: log.activeFocus ? KanteStyle.focusColor : KanteStyle.frameColor
            interactive: log.free
            opacity: log.phase === "ash" ? KanteStyle.doneOpacity : 1
        }

        ColumnLayout {
            id: body
            anchors { fill: parent; margins: KanteStyle.unit(10) }
            spacing: 0

            QQC2.Label {
                Layout.fillWidth: true
                text: KanteStyle.caps(log.modelData.name, font)
                color: log.free ? KanteStyle.textColor : KanteStyle.mutedTextColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize)
                elide: Text.ElideRight
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: log.phase === "ash" ? page.t("Asche", "Ash")
                    : log.phase === "burning" ? page.t("brennt", "burning")
                    : log.modelData.artist
                color: log.phase === "burning" ? KanteStyle.warningColor : KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                elide: Text.ElideRight
            }
        }

        TapHandler {
            enabled: log.free
            onTapped: page.feed(log.modelData)
        }
        HoverHandler { cursorShape: log.free ? Qt.PointingHandCursor : Qt.ArrowCursor }
    }
}
