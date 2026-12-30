import QtQuick
import QtCore
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Feuer: an album is a log. Tap one on the woodpile to put it on the fire (three at most).
// The lowest log burns: its songs play in order, then the next log's. The fire's size follows
// the fuel left and the music's level. A burned album is ash until tomorrow. The fire never
// goes silent by itself: when the last log is ash the coals keep glowing and the music goes on
// with what sounds alike (the core hands over after the last song); the logs are not laid on
// by themselves, as each one burns away for the day and that is the person's call.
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
    readonly property real floorFrac: 0.74 // floor line in the stage, from the top
    readonly property real fireScale: 0.4 // the fire is rendered at this share of the stage size
    readonly property real logLength: 0.3 // of the stage's short side
    readonly property real logThick: 0.06
    readonly property real logTilt: 20 // degrees between stacked logs
    readonly property real otherLogGlow: 0.35 // waiting logs glow less than the burning one
    readonly property real minLog: 0.25
    readonly property int ashPerRow: 8
    readonly property real levelGain: 2
    readonly property int glideMs: 900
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
    readonly property color nightColor: "#17100d" // the room's dark, a warm black
    readonly property color barkColor: "#4a2e1d"
    readonly property color charColor: "#1c100a"
    readonly property color coalColor: "#7a2a12"
    readonly property real emberOnly: 1 // coals at full glow while the radio plays
    readonly property real emberAsh: 0.4 // ash lying cold after a restart

    // Sizes glide, so a log laid on flares up and the last one dying sinks into coals.
    readonly property bool embers: burning.length === 0 && (song !== null || ashCount > 0)
    property real shownHeat: heat
    property real shownEmber: burning.length > 0 ? minHeat : (song !== null ? emberOnly : (ashCount > 0 ? emberAsh : 0))
    property real shownLevel: Math.min(1, app.level * levelGain)
    property real kick: 0
    Behavior on shownHeat { NumberAnimation { duration: page.glideMs } }
    Behavior on shownEmber { NumberAnimation { duration: page.glideMs } }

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
        app.playList(JSON.stringify(queue.map(function (s) { return s.id })), 0, "next")
    }

    // Follows the player: logs whose songs are all played are ash; after the last one the
    // player's own radio goes on and the fire is embers.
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

    // A damaged list must not keep the wood from loading.
    function burned() {
        try {
            var ids = JSON.parse(keep.ids)
            return Array.isArray(ids) ? ids : []
        } catch (why) {
            return []
        }
    }

    Component.onCompleted: {
        if (keep.day === today()) {
            var restored = {}
            burned().forEach(function (id) { restored[id] = true })
            ash = restored
        }
        shelfLoad.request = app.loadShelf("random", pileCount)
    }

    onStatusChanged: tend()

    Connections {
        target: page.app
        function onBeatsChanged() { kickAnim.restart() }
    }

    // A failed load leaves the shelf an earlier load left: the pile must not read it.
    LoadState {
        id: shelfLoad
        app: page.app
        z: 1
        blank: page.pile.length === 0
        emptyTitle: page.t("Kein Holz", "No wood")
        emptyText: page.t("Die Sammlung hat keine Alben zum Verbrennen.", "The library has no albums to burn.")
        onFinished: function (kind, outcome) {
            if (outcome !== "failed") {
                page.load()
            }
        }
    }

    // What has burned today; a new day starts with a full pile.
    Settings {
        id: keep
        location: page.app.memoryFile
        category: "feuer"
        property string day: ""
        property string ids: "[]"
    }

    NumberAnimation {
        id: kickAnim
        target: page
        property: "kick"
        from: 1
        to: 0
        duration: KanteStyle.durationSlow
    }

    Timer { id: noteTimer; interval: page.noteMs; onTriggered: page.note = "" }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The fire.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: page.nightColor
            clip: true

            // The wide glow on wall and floor, at full size so it stays smooth (shaders/feuer-glow.frag).
            ShaderEffect {
                anchors.fill: parent
                property real time: flames.time
                property real aspect: flames.aspect
                property real base: page.floorFrac
                property real heat: page.shownHeat
                property real ember: page.shownEmber
                property real level: page.shownLevel
                property real low: page.app.low
                property real beat: page.kick
                property color night: page.nightColor
                property color red: KanteStyle.stageLabelColor("red")
                property color orange: KanteStyle.stageLabelColor("orange")
                fragmentShader: "qrc:/klang/shaders/feuer-glow.frag.qsb"
            }

            // The flames, sparks and coals (shaders/feuer-flame.frag). Drawn
            // at a fraction of the size and scaled up: it is all soft light, and it saves the GPU.
            ShaderEffect {
                id: flames
                anchors.fill: parent
                layer.enabled: true
                layer.textureSize: Qt.size(Math.ceil(width * page.fireScale), Math.ceil(height * page.fireScale))
                layer.smooth: true
                property real time: 0
                property real aspect: width / Math.max(1, height)
                property real base: page.floorFrac
                property real heat: page.shownHeat
                property real ember: page.shownEmber
                property real level: page.shownLevel
                property real low: page.app.low
                property real beat: page.kick
                property color red: KanteStyle.stageLabelColor("red")
                property color orange: KanteStyle.stageLabelColor("orange")
                property color yellow: KanteStyle.stageLabelColor("yellow")
                fragmentShader: "qrc:/klang/shaders/feuer-flame.frag.qsb"

                NumberAnimation on time { from: 0; to: 3600; duration: 3600 * 1000; loops: Animation.Infinite; running: !page.paused }
            }

            // The logs in the fire shrink as their songs are played; the lowest glows.
            Repeater {
                model: page.burning
                delegate: ShaderEffect {
                    id: wood
                    required property var modelData
                    required property int index
                    readonly property real fuelLeft: modelData.duration > 0 ? page.remainingOf(modelData.id) / modelData.duration : 1
                    readonly property real reach: Math.min(stage.width, stage.height)

                    x: stage.width / 2 - width / 2
                    y: stage.height * page.floorFrac - height / 2 - index * height * 1.1
                    width: reach * page.logLength * Math.max(page.minLog, Math.min(1, fuelLeft))
                    height: reach * page.logThick
                    rotation: (index - 1) * page.logTilt
                    property real time: flames.time
                    property real aspect: width / Math.max(1, height)
                    property real glow: (index === 0 ? 1 : page.otherLogGlow) * (0.4 + 0.6 * page.shownLevel) * page.shownHeat
                    property real charred: 1 - Math.min(1, fuelLeft)
                    property real seed: index + 1
                    property color bark: page.barkColor
                    property color coal: page.coalColor
                    property color ember: KanteStyle.stageLabelColor("orange")
                    fragmentShader: "qrc:/klang/shaders/feuer-log.frag.qsb"

                    Behavior on width { NumberAnimation { duration: KanteStyle.durationSlow } }
                    NumberAnimation on opacity { from: 0; to: 1; duration: KanteStyle.durationSlow }
                }
            }

            // One grey mound per album burned today.
            Repeater {
                model: page.ashCount
                delegate: Rectangle {
                    required property int index
                    readonly property real reach: Math.min(stage.width, stage.height)
                    readonly property int row: Math.min(page.ashCount - Math.floor(index / page.ashPerRow) * page.ashPerRow, page.ashPerRow)
                    x: stage.width / 2 + ((index % page.ashPerRow) - (row - 1) / 2) * reach * 0.08 - width / 2
                    y: stage.height * page.floorFrac + reach * 0.05 + Math.floor(index / page.ashPerRow) * reach * 0.025
                    width: reach * 0.05
                    height: reach * 0.014
                    radius: height / 2
                    color: KanteStyle.tint(KanteStyle.stageTextColor, 0.3)
                }
            }

            // What burns now.
            ColumnLayout {
                anchors { top: parent.top; left: parent.left; right: parent.right; margins: page.margin; topMargin: page.headRoom }
                spacing: Kirigami.Units.smallSpacing / 2

                Text {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: KanteStyle.caps(page.song ? page.song.title
                        : page.burning.length > 0 ? ""
                        : page.ashCount > 0 ? page.t("Nur noch Glut", "Only embers left")
                        : page.t("Das Feuer ist aus", "The fire is out"), font)
                    color: KanteStyle.stageTextColor
                    font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.8)
                }
                Text {
                    textFormat: Text.PlainText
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
                        : page.embers && page.song ? page.song.artist + " · "
                            + page.t("Glut: es spielt, was ähnlich klingt. Leg ein Scheit nach.", "Embers: what sounds alike plays on. Add a log.")
                        : page.ashCount > 0 ? page.t("Nur Glut und Asche. Leg ein Scheit nach.", "Only embers and ash. Add a log.")
                        : page.t("Leg ein Album auf. Es brennt einmal, dann ist es Asche bis morgen.", "Put an album on. It burns once, then it is ash until tomorrow.")
                }
            }
        }

        // The woodpile.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: page.margin
            Layout.topMargin: Kirigami.Units.largeSpacing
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
                delegate: Log {}
                Wheel {
                    target: logs
                    keys: false
                }
                SideWheel {
                    view: logs
                }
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
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: KanteStyle.caps(log.modelData.name, font)
                color: log.free ? KanteStyle.textColor : KanteStyle.mutedTextColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize)
                elide: Text.ElideRight
            }
            QQC2.Label {
                textFormat: Text.PlainText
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
