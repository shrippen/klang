import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Treppenhaus: the collection lives in a house, seen in section. Four floors, two flats
// each, every flat plays one album (looping, one song of it) through its wall. The person
// stands in the stairwell:
//
//        ┌──────┬────┬──────┐
//   3    │ flat │ ☺  │ flat │   x = ±4 m, y = 0, z = (flat's floor - your floor) x 3 m
//        ├──────┤╲   ├──────┤   closed door: lowpass 500 Hz (the wall)
//   2    │ flat │ ╲  │ flat │   open door:   no strip (the engine glides between)
//        └──────┴────┴──────┘
//
// Above and below are heard only on headphones (binaural); on speakers by distance. Stairs
// close the open door. One door open at a time. Floors run from calm (bottom) to loud (top)
// by the mean energy of an album's songs; without energy, in the shelf's order.
//
// Screenshot hook (demo build only, window.arg): --act open  opens a door on the 2nd floor.
ModePage {
    id: page

    title: t("Treppenhaus", "Stairwell")
    thought: t(
        "Deine Sammlung wohnt in einem Haus. Jede Wohnung spielt ein Album, durch die Wand dumpf. Im Treppenhaus hörst du über dir, unter dir, nebenan, was gerade läuft, und gehst dem nach, was dich anzieht. Eine Tür öffnen heißt: zuhören.",
        "Your collection lives in a house. Every flat plays an album, muffled through the wall. In the stairwell you hear what plays above you, below you and next door, and follow what draws you. Opening a door means listening.")
    needs: t(
        "Quellen mit Höhe (oben und unten hört man nur binaural); ein Tiefpass je Quelle als Wand, der beim Öffnen gleitet; Navidrome-Alben als Wohnungen.",
        "Sources with height (above and below are heard only binaurally); a lowpass per source as the wall, gliding when the door opens; Navidrome albums as flats.")

    readonly property int floors: 4
    readonly property int perFloor: 2
    readonly property int shelfCount: 24
    // Songs per album asked for their sound: one score request each.
    readonly property int soundsPerAlbum: 4
    readonly property real storeyM: 3
    readonly property real sideM: 4
    readonly property real wallHz: 500
    readonly property real flatGain: 0.9
    // The scene is sent this often; the engine glides over `glideS` between.
    readonly property int sceneMs: 250
    readonly property real glideS: 0.6
    // A flat's light pulses with its song's beat: a shut door (dim) swings between `shutLow`
    // and `shutHigh`, an open one between `openLow` and `openHigh`, times the voice's level.
    // The level the engine reports is the voice's gain, not the signal, so the beat comes
    // from the song's tempo.
    readonly property real shutLow: 0.15
    readonly property real shutHigh: 0.6
    readonly property real openLow: 0.65
    readonly property real openHigh: 1
    readonly property real defaultBpm: 100
    // Geometry, in Kante units: the stairwell's width and the widest flat.
    readonly property real shaftUnits: 96
    readonly property real flatMaxUnits: 280
    readonly property real marginUnits: 14
    // Room above the house for the floor's name and the axis word.
    readonly property real headUnits: 52

    readonly property string act: window ? window.arg("--act", "") : ""

    property var flats: []
    property bool ordered: false
    property int floor: 0
    property bool started: false
    // Loads run one after the other: the shelf, then the sounds of its songs for the energy.
    property string waitFor: ""
    property bool seen: false
    property real time: 0
    NumberAnimation on time { from: 0; to: 3600; duration: 3600 * 1000; loops: Animation.Infinite; running: !page.paused }

    // Level heard per song id, from the engine.
    readonly property var heard: {
        var levels = {}
        var voices = status.voices || []
        for (var i = 0; i < voices.length; i++) {
            levels[voices[i].id] = voices[i].level
        }
        return levels
    }

    readonly property var opened: {
        for (var i = 0; i < flats.length; i++) {
            if (flats[i].open) {
                return flats[i]
            }
        }
        return null
    }
    readonly property string hearing: settings.dsp ? settings.dsp.hearing : "speakers"
    readonly property string hearingLine: hearing !== "headphones"
        ? t("Mit Kopfhörern hörst du auch oben und unten. Einstellungen, „Hören über“.",
            "With headphones you also hear above and below. Settings, “Listen on”.")
        : status.binaural === false
            ? t("Dieses Ausgabegerät kann nicht binaural: oben und unten klingen wie nebenan. Einstellungen, „Hören über“.",
                "This output device cannot do binaural: above and below sound like next door. Settings, “Listen on”.")
            : ""

    function mix(a, b, share) {
        return Qt.rgba(a.r + (b.r - a.r) * share, a.g + (b.g - a.g) * share, a.b + (b.b - a.b) * share, 1)
    }

    function mean(values) {
        return values.reduce(function (a, b) { return a + b }, 0) / values.length
    }

    function shelfSongIds() {
        var ids = []
        JSON.parse(app.shelf).forEach(function (album) {
            album.songs.slice(0, soundsPerAlbum).forEach(function (s) { ids.push(s.id) })
        })
        return ids
    }

    // Eight albums for the flats. With energy known for enough albums: spread evenly over
    // the energy range, calm below, loud above. Otherwise the shelf's own order.
    function build() {
        var energy = {}
        JSON.parse(app.catalog).forEach(function (s) { energy[s.id] = s.energy })

        var list = []
        JSON.parse(app.shelf).forEach(function (album) {
            if (album.songs.length === 0) {
                return
            }
            var values = album.songs.map(function (s) { return energy[s.id] }).filter(function (e) { return e !== undefined })
            list.push({ album: album, energy: values.length > 0 ? mean(values) : -1 })
        })

        var count = floors * perFloor
        var known = list.filter(function (h) { return h.energy >= 0 })
        ordered = known.length >= count
        var picks = []
        if (ordered) {
            known.sort(function (a, b) { return a.energy - b.energy })
            for (var i = 0; i < count; i++) {
                picks.push(known[Math.round(i * (known.length - 1) / (count - 1))])
            }
        } else {
            picks = list.slice(0, count)
        }

        flats = picks.map(function (h, i) {
            return {
                album: h.album,
                song: h.album.songs[0],
                floor: Math.floor(i / perFloor),
                side: i % perFloor === 0 ? -1 : 1,
                open: false
            }
        })
        floor = 0
        started = true
        applyAct()
        sing()
    }

    function applyAct() {
        if (act !== "open" || flats.length < 4) {
            return
        }
        floor = 1
        toggle(flats[2])
    }

    // The stairs close the open door.
    function go(step) {
        var next = Math.max(0, Math.min(floors - 1, floor + step))
        if (next === floor) {
            return
        }
        floor = next
        flats = flats.map(function (f) { return Object.assign({}, f, { open: false }) })
        sing()
    }

    // A door on the person's floor opens or closes; any other opens none.
    function toggle(flat) {
        if (flat.floor !== floor) {
            return
        }
        flats = flats.map(function (f) {
            return Object.assign({}, f, { open: f.album.id === flat.album.id && !flat.open })
        })
        sing()
    }

    function flatAt(side) {
        for (var i = 0; i < flats.length; i++) {
            if (flats[i].floor === floor && flats[i].side === side) {
                return flats[i]
            }
        }
        return null
    }

    function key(side) {
        var flat = flatAt(side)
        if (flat) {
            toggle(flat)
        }
    }

    // Every flat, relative to the listener: the wall is a lowpass while its door is shut.
    function sing() {
        if (!started || flats.length === 0) {
            return
        }
        var parts = flats.map(function (f) {
            var part = {
                id: f.song.id,
                gain: flatGain,
                place: { x: f.side * sideM, y: 0, z: (f.floor - floor) * storeyM }
            }
            if (!f.open) {
                part.strip = { lowpass: wallHz }
            }
            return part
        })
        app.scene(JSON.stringify(parts), glideS)
    }

    function levelOf(flat) { return Math.min(1, (heard[flat.song.id] || 0) / flatGain) }

    // The flat's light at `time`: a half beat of sin^2 per beat.
    function glowOf(flat, now) {
        var beat = Math.pow(Math.sin(now * (flat.song.bpm || defaultBpm) / 60 * Math.PI), 2)
        var low = flat.open ? openLow : shutLow
        var high = flat.open ? openHigh : shutHigh
        return levelOf(flat) * (low + (high - low) * beat)
    }

    function floorName(n) { return t(n + 1 + ". Stock", "Floor " + (n + 1)) }

    Component.onCompleted: {
        waitFor = "shelf"
        app.loadShelf("random", shelfCount)
        stage.forceActiveFocus()
    }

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
            page.seen = false
            // No shelf, no house; no catalog, a house without energy (the shelf's order).
            if (page.app.failed === page.waitFor && page.waitFor === "shelf") {
                page.waitFor = ""
                return
            }
            if (page.waitFor === "shelf") {
                page.waitFor = "catalog"
                page.app.loadSounds(JSON.stringify(page.shelfSongIds()))
                return
            }
            page.waitFor = ""
            page.build()
        }
    }

    Keys.onUpPressed: go(1)
    Keys.onDownPressed: go(-1)
    Keys.onLeftPressed: key(-1)
    Keys.onRightPressed: key(1)

    Timer {
        interval: page.sceneMs
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.sing()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        visible: page.flats.length > 0

        // The house in section.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true
            activeFocusOnTab: true
            Accessible.role: Accessible.Pane
            Accessible.name: page.t("Haus im Schnitt; Pfeil hoch und runter für die Treppe, links und rechts für die Türen",
                                    "House in section; arrow up and down for the stairs, left and right for the doors")

            readonly property real pad: KanteStyle.unit(page.marginUnits)
            readonly property real storey: Math.max(KanteStyle.unit(40), (height - KanteStyle.unit(page.headUnits) - pad - KanteStyle.unit(20)) / page.floors)
            readonly property real shaft: KanteStyle.unit(page.shaftUnits)
            readonly property real flatW: Math.min(KanteStyle.unit(page.flatMaxUnits), (width - pad * 2 - shaft) / 2 - KanteStyle.unit(24))
            readonly property real base: height - pad - KanteStyle.unit(20)
            readonly property real roof: base - storey * page.floors
            readonly property real cx: width / 2
            readonly property color wall: page.mix(KanteStyle.stageColor, KanteStyle.stageTextColor, 0.7)
            readonly property color room: page.mix(KanteStyle.stageColor, KanteStyle.stageTextColor, 0.12)
            readonly property color lamp: KanteStyle.stageLabelColor("yellow")
            readonly property color doorShut: KanteStyle.stageLabelColor("orange")

            // The facade: a wall-coloured slab behind shaft and flats.
            Rectangle {
                x: stage.cx - stage.shaft / 2 - stage.flatW - KanteStyle.unit(8)
                y: stage.roof - KanteStyle.unit(6)
                width: stage.flatW * 2 + stage.shaft + KanteStyle.unit(16)
                height: stage.storey * page.floors + KanteStyle.unit(12)
                color: stage.wall
            }
            Rectangle {
                x: stage.cx - stage.shaft / 2
                y: stage.roof
                width: stage.shaft
                height: stage.storey * page.floors
                color: KanteStyle.stageColor
            }

            // Stairs: one flight per floor.
            Repeater {
                model: page.floors
                delegate: Rectangle {
                    required property int index
                    readonly property real run: stage.shaft - KanteStyle.unit(8)
                    readonly property real rise: stage.storey
                    width: Math.hypot(run, rise)
                    height: KanteStyle.unit(2)
                    color: page.mix(KanteStyle.stageColor, KanteStyle.stageTextColor, 0.3)
                    x: stage.cx - width / 2
                    y: stage.base - (index + 0.5) * stage.storey - height / 2
                    rotation: -Math.atan2(rise, run) * 180 / Math.PI
                }
            }

            // Floor numbers on the left: the axis, calm below and loud above.
            Repeater {
                model: page.floors
                delegate: Text {
                    required property int index
                    x: stage.cx - stage.shaft / 2 - stage.flatW - KanteStyle.unit(8) - width - KanteStyle.unit(8)
                    y: stage.base - (index + 1) * stage.storey + (stage.storey - height) / 2
                    text: index + 1
                    color: index === page.floor ? KanteStyle.stageTextColor : KanteStyle.mutedTextColor
                    font: index === page.floor ? KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4) : KanteStyle.labelFont()
                }
            }
            Text {
                x: KanteStyle.unit(12)
                y: KanteStyle.unit(12)
                text: page.ordered ? page.t("Stock ↑ lauter", "Floor ↑ louder") : page.t("Stock", "Floor")
                color: KanteStyle.mutedTextColor
                font: KanteStyle.labelFont()
            }

            Repeater {
                model: page.flats
                delegate: Flat {}
            }

            Person {}

            // The floor, large, beside the stairs.
            Text {
                anchors { right: parent.right; top: parent.top; margins: KanteStyle.unit(10) }
                text: page.floorName(page.floor)
                color: KanteStyle.stageTextColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
            }
        }

        // What is open, the key to the picture, the stairs.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                Layout.fillWidth: true
                text: KanteStyle.caps(page.opened ? page.opened.album.artist + " · " + page.opened.album.name
                    : page.t("Alle Türen zu", "All doors shut"), font)
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
                color: KanteStyle.textColor
                elide: Text.ElideRight
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: page.floorName(page.floor) + " · " + (page.opened
                    ? page.t("Tür offen: " + page.opened.song.title, "Door open: " + page.opened.song.title)
                    : page.t("Tippe eine Tür auf deinem Stock an", "Tap a door on your floor"))
                color: KanteStyle.mutedTextColor
                elide: Text.ElideRight
            }
            QQC2.Label {
                Layout.fillWidth: true
                visible: page.hearingLine !== ""
                text: page.hearingLine
                color: KanteStyle.mutedTextColor
                wrapMode: Text.WordWrap
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: stage.lamp, text: page.t("Licht: ein Album, pulsiert im Takt", "Light: one album, pulses to the beat") },
                    { color: stage.doorShut, text: page.t("Tür zu: durch die Wand dumpf; offen: klar", "Door shut: muffled through the wall; open: clear") },
                    { color: stage.wall, text: page.ordered
                        ? page.t("Stock: nach Energie, unten ruhig, oben laut", "Floor: by energy, calm below, loud above")
                        : page.t("Stock: in der Reihenfolge des Regals", "Floor: in the shelf's order") }
                ]
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                KanteButton {
                    text: page.t("Treppe hoch ↑", "Stairs up ↑")
                    enabled: page.floor < page.floors - 1
                    onClicked: { page.go(1); stage.forceActiveFocus() }
                }
                KanteButton {
                    text: page.t("Treppe runter ↓", "Stairs down ↓")
                    enabled: page.floor > 0
                    onClicked: { page.go(-1); stage.forceActiveFocus() }
                }
            }
        }
    }

    // One flat: its room with the light, album and artist, and the door to the stairwell.
    component Flat: Item {
        id: flat
        required property var modelData
        readonly property bool mine: modelData.floor === page.floor
        readonly property real level: page.levelOf(modelData)
        readonly property real glow: page.glowOf(modelData, page.time)

        x: modelData.side < 0 ? stage.cx - stage.shaft / 2 - stage.flatW : stage.cx + stage.shaft / 2
        y: stage.base - (modelData.floor + 1) * stage.storey + KanteStyle.unit(3)
        width: stage.flatW
        height: stage.storey - KanteStyle.unit(6)

        Rectangle {
            anchors.fill: parent
            color: stage.room
        }
        Rectangle {
            x: KanteStyle.unit(8)
            y: KanteStyle.unit(8)
            width: parent.width - KanteStyle.unit(16)
            height: parent.height - KanteStyle.unit(8) - Math.max(titleBlock.height, KanteStyle.unit(30)) - KanteStyle.unit(8)
            color: stage.lamp
            opacity: flat.glow * 0.8
        }
        Column {
            id: titleBlock
            x: KanteStyle.unit(8)
            y: parent.height - height - KanteStyle.unit(5)
            width: parent.width - KanteStyle.unit(16) - KanteStyle.unit(16)
            Text {
                width: parent.width
                text: flat.modelData.album.name
                color: flat.mine ? KanteStyle.stageTextColor : KanteStyle.mutedTextColor
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 0.95)
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: flat.modelData.album.artist
                color: KanteStyle.mutedTextColor
                font: KanteStyle.labelFont()
                elide: Text.ElideRight
            }
        }

        // The door to the stairwell, and the light it lets out when open.
        Rectangle {
            x: flat.modelData.side < 0 ? parent.width - width * 0.2 : -width * 0.8
            y: parent.height - height
            width: KanteStyle.unit(12)
            height: parent.height * 0.5
            color: flat.modelData.open ? stage.lamp : stage.doorShut
            border.width: flat.mine ? KanteStyle.unit(2) : 0
            border.color: KanteStyle.stageTextColor
        }
        Rectangle {
            x: flat.modelData.side < 0 ? parent.width + KanteStyle.unit(4) : -width - KanteStyle.unit(4)
            y: parent.height - height
            width: KanteStyle.unit(28)
            height: parent.height * 0.5
            visible: flat.modelData.open
            color: stage.lamp
            opacity: 0.15 + 0.35 * flat.level
        }

        MouseArea {
            id: touch
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: flat.mine ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: { page.toggle(flat.modelData); stage.forceActiveFocus() }
            Accessible.role: Accessible.Button
            Accessible.name: flat.modelData.album.artist + ", " + flat.modelData.album.name + ", " + page.floorName(flat.modelData.floor)
                + (flat.modelData.open ? page.t(", Tür offen", ", door open") : "")
        }
        KanteHoverTip {
            target: touch
            text: flat.modelData.album.name + " · " + flat.modelData.album.artist + " · " + flat.modelData.song.title
        }
    }

    // The person, on the stairs of their floor.
    component Person: Item {
        readonly property real head: KanteStyle.unit(18)
        x: stage.cx - width / 2
        y: stage.base - page.floor * stage.storey - KanteStyle.unit(10) - height
        width: head
        height: head * 2.4
        Behavior on y { NumberAnimation { duration: KanteStyle.durationSlow } }

        Rectangle {
            width: parent.head
            height: width
            radius: width / 2
            color: stage.lamp
        }
        Rectangle {
            x: parent.head * 0.2
            y: parent.head * 1.1
            width: parent.head * 0.6
            height: parent.head * 1.3
            color: stage.lamp
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: page.flats.length === 0
        spacing: Kirigami.Units.largeSpacing

        KanteBusyIndicator {
            Layout.alignment: Qt.AlignHCenter
            running: page.app.busy !== ""
        }
        KanteEmptyState {
            readonly property bool loading: page.app.busy !== "" || page.waitFor !== ""
            readonly property bool failed: page.app.failed !== ""
            Layout.preferredWidth: Kirigami.Units.gridUnit * 20
            title: loading ? page.t("Lade das Haus", "Loading the house")
                : failed ? page.t("Laden fehlgeschlagen", "Loading failed")
                : page.t("Das Haus ist leer", "The house is empty")
            text: loading ? ""
                : failed ? page.app.trouble
                : page.t("Die Sammlung hat keine Alben.", "The library has no albums.")
        }
    }
}
