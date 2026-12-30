import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."
import "../range.js" as Range

// Geigerzähler: a counter for songs never heard. The songs lie on a field, mood to the
// right, energy up (catalog), but only the probe shows where you are. Move it; the nearer
// an unheard song, the faster it clicks. A tap or Enter digs the song up.
//
//   energy ↑   ·        ·          ◯ probe, reach R
//              ·   (◯)·  ·            unheard song inside R: rate = base + near + k² · peak
//              ·        ·  ·          k = 1 - distance / R
//              └─────────────→ mood
//
// The player has no click sound. The clicks are a flashing lamp, a needle and a rate per
// minute. For ears, the nearest unheard song is raised very quietly and heavily lowpassed
// (the "crackle" stand-in). A dug song fades in with `fadeTo` and stays marked.
//
// Unheard = `plays` 0 (Navidrome's play count in the catalog). The listening history is
// hours per album, not per song, so it cannot say this. Without AudioMuse-AI the songs of
// a random shelf lie in a seeded layout: nearness then means nothing about the sound.
//
// Screenshot hook (demo build only): --act near | dug  stands the probe by an unheard
// song, dug also digs it up.
ModePage {
    id: page
    byPointer: true

    title: t("Geigerzähler", "Geiger counter")
    thought: t(
        "Ein Messgerät für Lieder, die du noch nie gehört hast. Fahre die Sonde über das Feld: Sie knackt schneller, je näher ein ungehörtes Lied liegt. Tippe, und es wird ausgegraben.",
        "A counter for songs you have never heard. Move the probe over the field: it clicks faster the nearer an unheard song lies. Tap, and it is dug up.")
    needs: t(
        "Ungehört heißt: null Wiedergaben laut Navidrome. Energie und Stimmung je Stück aus AudioMuse-AI legen das Feld; ohne sie liegen die Lieder zufällig. Das Knacken siehst du an Lampe, Nadel und Rate; zu hören ist leise und dumpf das nächste ungehörte Lied.",
        "Unheard means zero plays according to Navidrome. Energy and mood per song from AudioMuse-AI form the field; without it the songs lie at random. You see the clicks on lamp, needle and rate, and hear the nearest unheard song, quiet and dull.")

    readonly property int catalogSize: 400
    readonly property int shelfSize: 40
    // Field margin (share of the side), so dots never sit on the edge.
    readonly property real fieldInset: 0.06
    // Reach of the probe and of a dig, in shares of the field's shorter side.
    readonly property real reach: 0.28
    readonly property real digReach: 0.05
    // Clicks per second: the background, the step on entering reach, the peak right on a song.
    readonly property real baseRate: 0.5
    readonly property real nearRate: 2
    readonly property real peakRate: 40
    readonly property real maxRate: baseRate + nearRate + peakRate
    readonly property real keyStep: 0.025
    readonly property int tickMs: 33
    readonly property int sceneMs: 250
    readonly property real flashDecay: 0.6
    // The crackle: very quiet, heavily lowpassed, from the middle of the song.
    readonly property real crackleGain: 0.03
    readonly property real crackleSpan: 0.12
    readonly property real crackleHz: 500
    readonly property real crackleFrom: 0.4
    readonly property real crackleFadeS: 0.3
    readonly property real digFadeS: 3
    readonly property real actOffset: 0.03
    readonly property int hashMod: 9973
    readonly property real mixA: 12.9898
    readonly property real mixB: 78.233
    readonly property real mixC: 43758.5453
    readonly property int gainSteps: 200
    readonly property int specks: 160
    readonly property real tipReach: 16
    readonly property real rareShare: 0.25

    readonly property string act: window ? window.arg("--act", "") : ""
    readonly property bool useShelf: app.ready && !app.muse
    readonly property var catalogSongs: {
        var list = app && catalogLoad.phase === "ok" ? JSON.parse(app.catalog) : []
        return list.filter(function (s) { return typeof s.energy === "number" && typeof s.valence === "number" })
            .map(function (s) { return place(s, s.valence, s.energy) })
    }
    readonly property var shelfSongs: {
        var albums = app && shelfLoad.phase === "ok" ? JSON.parse(app.shelf) : []
        var list = []
        for (var i = 0; i < albums.length; i++) {
            for (var j = 0; j < (albums[i].songs || []).length; j++) {
                var s = albums[i].songs[j]
                list.push(place(s, seeded(s.id, 1), seeded(s.id, 2)))
            }
        }
        return list
    }
    readonly property var songs: useShelf ? shelfSongs : catalogSongs
    // Unheard: no plays. A library without any (the demo) falls back to its least played
    // quarter, called "rarely heard" in the texts.
    readonly property var lonely: {
        var none = songs.filter(function (s) { return s.plays === 0 })
        if (none.length > 0 || songs.length === 0) {
            return none
        }
        var order = songs.slice().sort(function (a, b) { return a.plays - b.plays })
        return order.slice(0, Math.ceil(order.length * rareShare))
    }
    readonly property bool rare: songs.length > 0 && !songs.some(function (s) { return s.plays === 0 })
    readonly property bool ready: lonely.length > 0
    readonly property color phosphor: KanteStyle.stageLabelColor("green")

    property real probeX: 0.5
    property real probeY: 0.5
    property var finds: []
    property string playing: ""
    property real flash: 0
    property real rate: baseRate
    property var closest: null
    property string lastScene: ""
    property bool findHeard: false
    property string notice: ""
    property bool placed: false

    // A repeatable number 0..1 from a text and a salt (a short string hash, then a sine mix).
    function seeded(id, salt) {
        var h = salt
        for (var i = 0; i < id.length; i++) {
            h = (h * 31 + id.charCodeAt(i)) % hashMod
        }
        var mix = Math.sin(h * mixA + salt * mixB) * mixC
        return mix - Math.floor(mix)
    }

    // A song on the field: x by mood, y by energy (up), inside the margin.
    function place(s, mood, energy) {
        return {
            id: s.id, title: s.title, artist: s.artist, plays: s.plays || 0, duration: s.duration || 0,
            x: fieldInset + mood * (1 - 2 * fieldInset), y: fieldInset + (1 - energy) * (1 - 2 * fieldInset)
        }
    }

    function isFound(id) {
        return finds.some(function (f) { return f.id === id })
    }

    function pending() {
        return lonely.filter(function (s) { return !isFound(s.id) })
    }

    // Distance from the probe in shares of the field's shorter side.
    function away(s) {
        var w = field.width
        var h = field.height
        return Math.hypot((s.x - probeX) * w, (s.y - probeY) * h) / Math.min(w, h)
    }

    // The nearest undug unheard song, with its distance; null when none is left.
    function nearestUnheard() {
        var pick = null
        var list = pending()
        for (var i = 0; i < list.length; i++) {
            var d = away(list[i])
            if (!pick || d < pick.d) {
                pick = { song: list[i], d: d }
            }
        }
        return pick
    }

    function closeness(pick) {
        return pick && pick.d < reach ? 1 - pick.d / reach : 0
    }

    function move(dx, dy) {
        probeX = Range.clamp(probeX + dx)
        probeY = Range.clamp(probeY + dy)
    }

    function probeAt(x, y) {
        probeX = Range.clamp(x / field.width)
        probeY = Range.clamp(y / field.height)
    }

    function dig() {
        var pick = nearestUnheard()
        if (!pick || pick.d > digReach) {
            notice = t("Nichts unter der Sonde.", "Nothing under the probe.")
            return
        }
        var list = finds.slice()
        list.push(pick.song)
        finds = list
        play(pick.song.id)
        notice = ""
    }

    function play(id) {
        playing = id
        // Already the song playing: nothing to start, and the find is heard.
        if (song && song.id === id) {
            findHeard = true
            return
        }
        findHeard = false
        app.fadeTo(id, digFadeS)
    }

    // The crackle of the nearest unheard song, as a scene. Sent when it changes, and once
    // more (empty) when it ends. A scene replaces a song `fadeTo` started, so while a find
    // plays the crackle keeps quiet; `fadeTo` itself lets the crackle glide out as the
    // find fades in.
    function sing() {
        if (playing !== "") {
            return
        }
        var parts = []
        var k = closeness(closest)
        if (k > 0) {
            parts.push({
                id: closest.song.id, start: closest.song.duration * crackleFrom,
                gain: crackleGain + k * k * crackleSpan, strip: { lowpass: crackleHz }
            })
        }
        var key = parts.length === 0 ? "" : parts[0].id + Math.round(parts[0].gain * gainSteps)
        if (key === lastScene) {
            return
        }
        lastScene = key
        app.scene(JSON.stringify(parts), crackleFadeS)
    }

    // The find is over once the player has moved on from it (it was the song, then is not).
    onSongChanged: {
        if (playing === "") {
            return
        }
        var now = song ? song.id : ""
        if (now === playing) {
            findHeard = true
            return
        }
        if (findHeard) {
            playing = ""
            findHeard = false
            lastScene = ""
        }
    }

    // A `fadeTo` that failed says so in `trouble`, as "<title>: <why>": the find never starts,
    // the crackle may sing. Other troubles (scrobble, server) are not about the find.
    Connections {
        target: page.app
        function onTroubleChanged() {
            if (page.playing === "" || page.findHeard) {
                return
            }
            var find = page.finds.filter(function (f) { return f.id === page.playing })[0]
            if (!find || page.app.trouble.indexOf(find.title + ": ") !== 0) {
                return
            }
            page.playing = ""
            page.lastScene = ""
        }
    }

    // One step of the counter: the rate from the nearest song, clicks by chance.
    function tick() {
        closest = nearestUnheard()
        var k = closeness(closest)
        rate = baseRate + (k > 0 ? nearRate + k * k * peakRate : 0)
        flash *= flashDecay
        if (Math.random() < rate * tickMs / 1000) {
            flash = 1
        }
        cvs.requestPaint()
    }

    function startAct() {
        if (placed || act === "" || !ready) {
            return
        }
        placed = true
        var s = pending()[0]
        probeX = Math.min(1, s.x + actOffset)
        probeY = Math.max(0, s.y - actOffset)
        if (act === "dug") {
            probeX = s.x
            probeY = s.y
            closest = nearestUnheard()
            dig()
        }
    }

    function loadSongs() {
        if (useShelf) {
            shelfLoad.request = app.loadShelf("random", shelfSize)
        }
    }

    onUseShelfChanged: loadSongs()
    onReadyChanged: startAct()
    Component.onCompleted: {
        catalogLoad.request = app.loadCatalog(catalogSize)
        loadSongs()
        startAct()
        field.forceActiveFocus()
    }

    Timer {
        interval: page.tickMs
        running: page.ready && !page.paused
        repeat: true
        onTriggered: page.tick()
    }
    Timer {
        interval: page.sceneMs
        running: page.ready && !page.paused
        repeat: true
        onTriggered: page.sing()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.ready

        Rectangle {
            id: field
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            focus: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Feld der Lieder: Pfeiltasten bewegen die Sonde, Enter oder Leertaste gräbt aus.",
                                    "Field of songs: arrow keys move the probe, Enter or space digs.")

            readonly property color ink: KanteStyle.stageTextColor
            readonly property color dim: page.stageMutedColor
            readonly property real pad: page.margin

            Keys.onPressed: function (e) {
                var moves = {}
                moves[Qt.Key_Left] = [-1, 0]; moves[Qt.Key_Right] = [1, 0]
                moves[Qt.Key_Up] = [0, -1]; moves[Qt.Key_Down] = [0, 1]
                if (moves[e.key]) {
                    page.move(moves[e.key][0] * page.keyStep, moves[e.key][1] * page.keyStep)
                    e.accepted = true
                    return
                }
                if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) {
                    page.dig()
                    e.accepted = true
                }
            }

            KanteCanvas {
                id: cvs
                anchors.fill: parent
                repaintOn: [page.finds, width, height]
                onWidthChanged: requestPaint()

                onPaint: {
                    var g = getContext("2d")
                    g.reset()
                    var phos = page.phosphor
                    var s = Math.min(width, height)
                    var heat = Math.min(0.5, page.rate / page.maxRate * 1.5)

                    // Noise specks, fixed: the static of the counter.
                    g.fillStyle = Qt.alpha(phos, 0.08)
                    for (var n = 0; n < page.specks; n++) {
                        g.fillRect(page.seeded("n" + n, 1) * width, page.seeded("n" + n, 2) * height, 2, 2)
                    }

                    // Axes: only where the position carries a meaning.
                    g.fillStyle = field.dim
                    g.font = Math.max(12, Kirigami.Units.gridUnit * 0.75) + "px sans-serif"
                    g.textAlign = "center"
                    if (!page.useShelf) {
                        g.fillText(page.t("Stimmung: traurig → hell", "Mood: sad → bright"), width / 2, height - page.margin)
                        g.save()
                        g.translate(page.margin + 10, height / 2)
                        g.rotate(-Math.PI / 2)
                        g.fillText(page.t("Energie: ruhig → wild", "Energy: calm → wild"), 0, 0)
                        g.restore()
                    }

                    // Finds: a ring and the title.
                    g.lineWidth = 2
                    for (var i = 0; i < page.finds.length; i++) {
                        var f = page.finds[i]
                        var x = f.x * width
                        var y = f.y * height
                        g.strokeStyle = phos
                        g.beginPath()
                        g.arc(x, y, 11, 0, Math.PI * 2)
                        g.stroke()
                        g.fillStyle = field.ink
                        g.fillText(f.title, Math.min(width - 60, Math.max(60, x)), y - 18)
                    }

                    // The probe: reach as a glow that brightens with the rate, ring, cross.
                    var cx = page.probeX * width
                    var cy = page.probeY * height
                    var glow = g.createRadialGradient(cx, cy, 0, cx, cy, s * page.reach)
                    glow.addColorStop(0, Qt.alpha(phos, 0.08 + heat))
                    glow.addColorStop(1, Qt.alpha(phos, 0))
                    g.fillStyle = glow
                    g.beginPath()
                    g.arc(cx, cy, s * page.reach, 0, Math.PI * 2)
                    g.fill()
                    g.strokeStyle = phos
                    g.beginPath()
                    g.arc(cx, cy, 16, 0, Math.PI * 2)
                    g.moveTo(cx - 26, cy)
                    g.lineTo(cx + 26, cy)
                    g.moveTo(cx, cy - 26)
                    g.lineTo(cx, cy + 26)
                    g.stroke()
                }
            }

            // The readout: lamp (flashes on every click), rate, needle, finds.
            RowLayout {
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: field.pad; topMargin: page.headRoom }
                spacing: KanteStyle.unit(12)

                Rectangle {
                    Layout.preferredWidth: KanteStyle.unit(14)
                    Layout.preferredHeight: KanteStyle.unit(14)
                    color: page.phosphor
                    opacity: 0.15 + 0.85 * page.flash
                }
                Text {
                    textFormat: Text.PlainText
                    text: KanteStyle.caps(page.t("Rate", "Rate"), font) + " " + Math.round(page.rate * 60) + " / min"
                    color: field.ink
                    font: KanteStyle.monoFont(Kirigami.Theme.defaultFont.pointSize * 1.4, true)
                }
                Item {
                    Layout.fillWidth: true
                    Layout.minimumWidth: KanteStyle.unit(80)
                    Layout.preferredHeight: KanteStyle.unit(10)

                    Rectangle {
                        anchors.fill: parent
                        color: Qt.alpha(field.ink, 0.15)
                    }
                    Rectangle {
                        x: Math.min(1, page.rate / page.maxRate) * (parent.width - width)
                        width: KanteStyle.unit(3)
                        height: parent.height
                        color: KanteStyle.stageLabelColor("red")
                        Behavior on x { NumberAnimation { duration: 120 } }
                    }
                }
                Text {
                    textFormat: Text.PlainText
                    text: page.t("Funde ", "Finds ") + page.finds.length + " / " + page.lonely.length
                    color: field.dim
                    font: KanteStyle.labelFont()
                }
            }

            MouseArea {
                id: pointer
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.CrossCursor
                // A screenshot act keeps the probe where it put it.
                onPositionChanged: if (page.act === "") { page.probeAt(mouseX, mouseY) }
                onPressed: {
                    page.probeAt(mouseX, mouseY)
                    field.forceActiveFocus()
                    page.dig()
                }
                Accessible.role: Accessible.Button
                Accessible.name: page.t("Sonde; tippen gräbt aus", "Probe; tap digs")
            }
            KanteHoverTip {
                target: pointer
                // A found song under the pointer; the unheard stay unnamed until dug.
                readonly property var hit: page.finds.filter(function (f) {
                    return Math.hypot(f.x * field.width - pointer.mouseX, f.y * field.height - pointer.mouseY) < page.tipReach
                })[0]
                text: hit ? hit.title + " · " + hit.artist : ""
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: page.margin
            Layout.topMargin: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.notice !== "" ? page.notice
                    : page.finds.length === 0 ? page.t("Fahre über das Feld; knackt es schnell, tippe.", "Move over the field; when it clicks fast, tap.")
                    : page.pending().length === 0 ? page.t("Alle ungehörten Lieder sind ausgegraben.", "Every unheard song is dug up.")
                    : page.t("Fund! ", "Found! ") + page.finds[page.finds.length - 1].title + " · " + page.finds[page.finds.length - 1].artist
                color: KanteStyle.textColor
                wrapMode: Text.WordWrap
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: page.t("Das Knacken siehst du: Lampe, Nadel und Rate. Zu hören ist nur das nächste ungehörte Lied, sehr leise und dumpf. Läuft ein Fund, schweigt es.",
                             "You see the clicks: lamp, needle and rate. You hear only the nearest unheard song, very quiet and dull. While a find plays, it is silent.")
                              + (page.rare ? " " + page.t("Du hast jedes Lied schon gespielt: „ungehört“ heißt hier die am wenigsten gespielten.",
                                                          "You have played every song: “unheard” here means the least played.") : "")
                              + (page.useShelf ? " " + page.t("Ohne AudioMuse-AI liegen die Lieder zufällig: Nähe sagt nichts über den Klang.",
                                                              "Without AudioMuse-AI the songs lie at random: nearness says nothing about the sound.") : "")
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: page.phosphor, text: page.t("Sonde und Lampe: Reichweite, Klick; Rate in Klicks pro Minute", "Probe and lamp: reach, click; rate in clicks per minute") },
                    { color: KanteStyle.stageLabelColor("red"), text: page.t("Nadel: Rate, rechts schneller", "Needle: rate, faster to the right") },
                    { color: page.phosphor, marker: "ring", text: page.t("Ring: ausgegrabenes Lied (ungehörte bleiben unsichtbar)", "Ring: a dug-up song (unheard ones stay invisible)") }
                ]
            }
            Flow {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing
                visible: page.finds.length > 0

                Repeater {
                    model: page.finds

                    KanteChip {
                        required property var modelData
                        text: modelData.title + " · " + modelData.artist
                        chipColor: page.phosphor
                        choice: true
                        checked: page.playing === modelData.id
                        onClicked: page.play(modelData.id)
                    }
                }
            }
        }
    }

    // The field comes from the catalog, or from the shelf when AudioMuse-AI is missing.
    LoadState {
        id: catalogLoad
        app: page.app
        display: false
    }
    LoadState {
        id: shelfLoad
        app: page.app
        display: false
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: !page.ready
        spacing: Kirigami.Units.largeSpacing

        readonly property var load: page.useShelf ? shelfLoad : catalogLoad
        readonly property bool waiting: load.phase === "loading" || load.phase === "idle"

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: parent.waiting
        }
        KanteEmptyState {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: parent.waiting ? page.t("Lade das Feld", "Loading the field")
                : parent.load.phase === "failed" ? page.t("Das Feld ließ sich nicht laden", "The field did not load")
                : page.t("Kein Feld", "No field")
            text: parent.waiting ? ""
                : parent.load.phase === "failed" ? parent.load.reason
                : page.t("Keine Lieder gefunden. Navidrome und AudioMuse-AI einrichten, dann hat das Feld etwas zu messen.",
                         "No songs found. Set up Navidrome and AudioMuse-AI, then the field has something to measure.")
        }
    }
}
