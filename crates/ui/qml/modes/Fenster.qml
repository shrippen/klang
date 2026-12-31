import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Offene Fenster: a night street seen from the side. Houses are albums, sorted from still
// (left) to loud (right); the person walks, and the songs of every house in earshot are heard
// together, by distance (app.scene; parts loop, so standing still never ends the music).
// Whoever stands still for a while has chosen: that house's album plays through, then the
// player goes on with what sounds alike; walking on returns to the street. Walking starts
// sound on the first interaction.
//
// Screenshot hook (demo build only, window.arg): --act walk  walks to the middle of the street.
ModePage {
    id: page

    title: t("Offene Fenster", "Open windows")
    thought: t("Die meiste Musik unseres Lebens haben wir nicht ausgesucht. Sie kam aus einem Fenster, einem Auto, dem Nebenzimmer. Hier gehst du an Häusern vorbei und hörst, was herausdringt. Wer stehen bleibt, hat gewählt.",
               "Most of the music in our lives we did not choose. It came from a window, a car, the next room. Here you walk past houses and hear what drifts out. Whoever stands still has chosen.")
    needs: t("Eine Anordnung nach Ähnlichkeit aus AudioMuse (hier: nach Energie) und mehrere Streams gleichzeitig, mit Lautstärke nach Abstand.",
             "An arrangement by similarity from AudioMuse (here: by energy) and several streams at once, loud by distance.")

    readonly property int albumCount: 24
    readonly property int catalogCount: 300
    readonly property int floorsMin: 3
    readonly property int floorsSpread: 3
    readonly property int columns: 3
    readonly property real housePerFloor: 3.7 // house width in floor heights
    readonly property real earshot: 0.9 // reach of a window in house widths
    readonly property real audible: 0.3 // loudness from which a house is "heard"
    readonly property real mixStep: 0.02 // level change that is worth a new scene call
    readonly property int mixInterval: 80
    readonly property real actOffset: 0.15 // the screenshot walk stops just beside a house
    readonly property real startHouse: 2.5 // where the walk begins, in houses from the left end
    readonly property real keyStep: 0.35 // house widths per arrow key press
    readonly property real wheelStep: 0.5 // house widths per wheel notch
    readonly property int wheelNotch: 120
    readonly property int maxVoices: 4 // houses sounding at once
    readonly property real voiceFloor: 0.02 // loudness below which a house is not played
    readonly property real quietest: 0.5 // the loudest house is lifted to this, so the street never falls silent
    readonly property real gainStep: 0.05
    readonly property real mixFade: 0.3 // seconds levels glide
    readonly property real chosenFade: 3 // seconds the chosen album fades in
    readonly property int dwellS: 8 // seconds of standing still that choose a house
    readonly property real stillEps: 0.04 // house widths that still count as standing
    readonly property real leaveDist: 0.35 // house widths walked from the chosen house to leave it
    readonly property real rainBase: 0.3
    readonly property real weatherScale: 0.5 // rain and fog are drawn at this share of the stage size
    readonly property real fogBase: 0.6
    readonly property real groundFrac: 0.74
    readonly property real parallaxStep: 1 // stage heights per stage height walked
    readonly property color lampColor: "#ffd27a" // window and lamp light, as in the sketch
    readonly property color skyTopColor: "#080b1c"
    readonly property color skyLowColor: "#2a2f58"
    readonly property color roadColor: "#0d1126"
    readonly property color wallColor: "#232a4a"
    readonly property color glassColor: "#121733"
    readonly property color mistColor: "#aab4d8"
    readonly property real overshoot: 0.4 // house widths walkable beyond the ends

    // Street geometry follows the stage height, so it fits 700x600 as well as 1100x760.
    readonly property real floorH: stage.height * 0.115
    readonly property real houseW: floorH * housePerFloor
    readonly property real groundY: stage.height * groundFrac

    property var houses: []
    property real pos: 0
    property bool started: false
    property bool acted: false
    property string mixKey: ""
    property real kick: 0
    property real time: 0
    property int chosen: -1 // index of the house whose album plays through, or -1
    property int still: 0
    property real stillAt: 0
    NumberAnimation on time { from: 0; to: 3600; duration: 3600 * 1000; loops: Animation.Infinite; running: !page.paused }

    readonly property real endPos: (houses.length - 1) * houseW
    readonly property int leftIndex: Math.max(0, Math.min(houses.length - 2, Math.floor(pos / houseW)))
    readonly property real ratio: Math.max(0, Math.min(1, (pos - leftIndex * houseW) / houseW))
    readonly property int nearIndex: ratio < 0.5 ? leftIndex : Math.min(houses.length - 1, leftIndex + 1)
    readonly property var nearHouse: houses.length > 0 ? houses[nearIndex] : null
    readonly property bool hearing: started && nearHouse !== null && loudness(nearHouse) > audible
    readonly property var heard: chosen >= 0 ? song : (hearing ? heardSong() : null)

    function loudness(house) {
        var g = Math.max(0, 1 - Math.abs(house.x - pos) / (earshot * houseW))
        return g * g
    }

    // The song of the nearest house; the player's own if it is from that album.
    function heardSong() {
        var album = nearHouse.album
        if (song && song.albumId === album.id) {
            return song
        }
        return album.songs[0]
    }

    function move(dx) {
        started = true
        pos = Math.max(-overshoot * houseW, Math.min(endPos + overshoot * houseW, pos + dx))
    }

    // Albums sorted by the mean energy of their songs; albums without analysis keep their order.
    function build() {
        var shelf = shelfLoad.phase === "ok" ? JSON.parse(app.shelf) : []
        var energy = {}
        var catalog = catalogLoad.phase === "ok" ? JSON.parse(app.catalog) : []
        catalog.forEach(function (s) { energy[s.id] = s.energy })

        var list = []
        shelf.forEach(function (album, i) {
            if (album.songs.length === 0) {
                return
            }
            var values = album.songs.map(function (s) { return energy[s.id] }).filter(function (e) { return e !== undefined })
            var mean = values.length > 0
                ? values.reduce(function (a, b) { return a + b }, 0) / values.length
                : i / Math.max(1, shelf.length - 1)
            list.push({ album: album, energy: mean, seed: i })
        })
        list.sort(function (a, b) { return a.energy - b.energy })

        list.forEach(function (h, i) {
            h.x = i * houseW
            h.floors = floorsMin + (h.seed * 7 + 3) % floorsSpread
            h.lit = (h.seed * 5 + 1) % (h.floors * columns)
            h.color = KanteStyle.labels[h.seed % KanteStyle.labels.length]
        })
        if (houses.length === 0 && list.length > 0) {
            pos = houseW * startHouse
        }
        houses = list
        applyAct()
    }

    function applyAct() {
        if (acted || houses.length < 2 || window.arg("--act", "") !== "walk") {
            return
        }
        acted = true
        pos = (Math.round(houses.length / 2) + actOffset) * houseW
        started = true
    }

    // Plays the houses in earshot together, the nearest loudest; the loudest is lifted to
    // `quietest`, so even between two houses something is heard.
    function mix() {
        if (!started || houses.length < 2 || chosen >= 0) {
            return
        }
        var near = houses.map(function (h) { return { id: h.album.songs[0].id, gain: loudness(h) } })
            .filter(function (v) { return v.gain > voiceFloor })
            .sort(function (x, y) { return y.gain - x.gain })
            .slice(0, maxVoices)
        if (near.length === 0) {
            return
        }
        var lift = Math.max(1, quietest / near[0].gain)
        var list = near.map(function (v) {
            var g = Math.min(1, v.gain * lift)
            return { id: v.id, gain: Math.round(g / gainStep) * gainStep, start: 0 }
        })
        var key = JSON.stringify(list)
        if (key === mixKey) {
            return
        }
        mixKey = key
        app.scene(key, mixFade)
    }

    // Once a second: still for `dwellS` seconds in earshot of a house chooses it; walking away
    // from the chosen house gives the street back.
    function dwell() {
        var moved = Math.abs(pos - stillAt) > stillEps * houseW
        stillAt = pos
        still = moved ? 0 : still + 1
        if (chosen >= 0) {
            if (Math.abs(pos - houses[chosen].x) > leaveDist * houseW) {
                chosen = -1
                mixKey = ""
                mix()
            }
            return
        }
        if (still < dwellS || !hearing) {
            return
        }
        chosen = nearIndex
        var ids = houses[chosen].album.songs.map(function (x) { return x.id })
        app.playList(JSON.stringify(ids), chosenFade, "next")
    }

    Component.onCompleted: {
        shelfLoad.request = app.loadShelf("random", albumCount)
        catalogLoad.request = app.loadCatalog(catalogCount)
        street.forceActiveFocus()
    }

    Connections {
        target: page.app
        function onBeatsChanged() { kickAnim.restart() }
    }

    // The houses come from the shelf; the catalog only adds the energy to sort them by.
    LoadState {
        id: shelfLoad
        app: page.app
        z: 1
        blank: page.houses.length === 0
        emptyTitle: page.t("Keine Fenster", "No windows")
        emptyText: page.t("Die Sammlung hat keine Alben, die hier wohnen könnten.", "The library has no albums to live here.")
        onFinished: page.build()
    }

    LoadState {
        id: catalogLoad
        app: page.app
        display: false
        onFinished: page.build()
    }

    Timer {
        interval: page.mixInterval
        running: page.started
        repeat: true
        onTriggered: page.mix()
    }

    Timer {
        interval: 1000
        running: page.started && !page.paused
        repeat: true
        onTriggered: page.dwell()
    }

    NumberAnimation {
        id: kickAnim
        target: page
        property: "kick"
        from: 1
        to: 0
        duration: KanteStyle.durationSlow
    }

    NumberAnimation {
        id: stepAnim
        target: page
        property: "pos"
        duration: KanteStyle.duration
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The street.
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: KanteStyle.stageColor
            clip: true

            Item {
                id: street
                anchors.fill: parent
                focus: true
                activeFocusOnTab: true
                Accessible.role: Accessible.Slider
                Accessible.name: page.t("Straße; ziehen oder Pfeiltasten zum Gehen", "Street; drag or arrow keys to walk")

                Keys.onLeftPressed: page.move(-page.keyStep * page.houseW)
                Keys.onRightPressed: page.move(page.keyStep * page.houseW)

                DragHandler {
                    target: null
                    xAxis.enabled: true
                    yAxis.enabled: false
                    property real last: 0
                    onActiveChanged: last = 0
                    onTranslationChanged: {
                        page.move(last - translation.x)
                        last = translation.x
                    }
                }
                WheelHandler {
                    onWheel: function (e) {
                        page.move(-(e.angleDelta.y + e.angleDelta.x) / page.wheelNotch * page.wheelStep * page.houseW)
                    }
                }
                TapHandler { onTapped: { page.started = true; street.forceActiveFocus() } }

                // Sky, far skyline and the wet road (shaders/fenster-night.frag).
                ShaderEffect {
                    anchors.fill: parent
                    property real time: page.time
                    property real aspect: width / Math.max(1, height)
                    property real scroll: page.pos / Math.max(1, stage.height) * page.parallaxStep
                    property real ground: page.groundFrac
                    property real level: page.app.level
                    property color skyTop: page.skyTopColor
                    property color skyLow: page.skyLowColor
                    property color road: page.roadColor
                    property color lamp: page.lampColor
                    fragmentShader: "qrc:/klang/shaders/fenster-night.frag.qsb"
                }

                Repeater {
                    model: page.houses
                    delegate: House {}
                }

                Repeater {
                    model: page.signs
                    delegate: Sign {}
                }

                Walker {}

                // Rain and fog over everything (shaders/fenster-rain.frag).
                ShaderEffect {
                    anchors.fill: parent
                    property real time: page.time
                    property real aspect: width / Math.max(1, height)
                    property real scroll: page.pos / Math.max(1, stage.height)
                    property real ground: page.groundFrac
                    layer.enabled: true
                    layer.textureSize: Qt.size(Math.ceil(width * page.weatherScale), Math.ceil(height * page.weatherScale))
                    layer.smooth: true
                    property real rain: page.rainBase + 0.4 * page.app.level
                    property real fog: page.fogBase
                    property color mist: page.mistColor
                    fragmentShader: "qrc:/klang/shaders/fenster-rain.frag.qsb"
                }
            }

            // Axis: which way is still, which loud.
            Text {
                textFormat: Text.PlainText
                anchors { top: parent.top; left: parent.left; margins: page.margin; topMargin: page.headRoom }
                text: "← " + page.t("still", "quiet")
                color: KanteStyle.stageTextColor
                font: KanteStyle.labelFont()
            }
            Text {
                textFormat: Text.PlainText
                anchors { top: parent.top; right: parent.right; margins: page.margin; topMargin: page.headRoom }
                text: page.t("laut", "loud") + " →"
                color: KanteStyle.stageTextColor
                font: KanteStyle.labelFont()
            }
        }

        // What is heard, and the key to the picture.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: page.margin
            Layout.topMargin: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: KanteStyle.caps(!page.started ? page.t("Geh die Straße entlang", "Walk down the street")
                    : page.heard ? page.heard.title
                    : page.t("Zwischen zwei Häusern", "Between two houses"), font)
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
                color: KanteStyle.textColor
                elide: Text.ElideRight
            }
            QQC2.Label {
                textFormat: Text.PlainText
                Layout.fillWidth: true
                text: !page.started ? page.t("ziehen, wischen oder Pfeiltasten", "drag, swipe or arrow keys")
                    : page.chosen >= 0 ? page.heard.artist + " · " + page.t("Du bleibst: das Album läuft, dann mehr davon", "You stay: the album plays, then more like it")
                    : page.heard ? page.heard.artist + " · " + page.t("aus »", "from “") + page.nearHouse.album.name + page.t("«", "”")
                    : page.t("von beiden Seiten ein wenig", "a little from both sides")
                color: KanteStyle.mutedTextColor
                elide: Text.ElideRight
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: KanteStyle.labelColor("yellow"), text: page.t("Fenster: ein Album, leuchtet im Takt", "Window: one album, lit to the beat") },
                    { color: page.wallColor, text: page.t("Haus: Album, nach Energie geordnet; stehen bleiben wählt es", "House: album, ordered by energy; standing still picks it") }
                ]
            }
        }
    }

    // Street signs name the quarters: first house, middle, last three.
    readonly property var signs: houses.length < 3 ? [] : [
        { at: 0, name: t("Stille Gasse", "Quiet Lane") },
        { at: Math.floor(houses.length / 2), name: t("Mittelweg", "Middle Way") },
        { at: Math.max(0, houses.length - 3), name: t("Laute Meile", "Loud Mile") }
    ]

    // The person under a street lamp, in the middle; the lamp's light and a small figure that
    // bobs while walking (shaders/fenster-lamp.frag).
    component Walker: Item {
        readonly property real postH: page.floorH * 2.6
        readonly property real stride: page.floorH * 0.5 // distance walked per step
        readonly property real bob: Math.abs(Math.sin(page.pos / stride * Math.PI)) * page.floorH * 0.03

        x: street.width / 2
        y: page.groundY

        Rectangle {
            x: -page.floorH * 0.9
            y: -parent.postH
            width: page.floorH * 0.05
            height: parent.postH
            color: KanteStyle.tint(page.lampColor, 0.25)
        }
        ShaderEffect {
            x: -page.floorH * 0.9 - width / 2
            y: -parent.postH
            width: page.floorH * 3
            height: parent.postH
            property real time: page.time
            property real aspect: width / Math.max(1, height)
            property real level: page.app.level
            property color glow: page.lampColor
            fragmentShader: "qrc:/klang/shaders/fenster-lamp.frag.qsb"
        }
        Rectangle {
            x: -width / 2
            y: -height - parent.bob
            width: page.floorH * 0.16
            height: page.floorH * 0.5
            radius: width / 2
            color: KanteStyle.stageTextColor
        }
        Rectangle {
            x: -width / 2
            y: -page.floorH * 0.72 - parent.bob
            width: page.floorH * 0.22
            height: width
            radius: width / 2
            color: KanteStyle.stageTextColor
        }
    }

    component Sign: Item {
        required property var modelData
        readonly property real signX: street.width / 2 + modelData.at * page.houseW - page.pos - page.houseW / 2
        x: signX
        y: page.groundY - page.floorH * 0.07
        visible: signX > -page.houseW && signX < street.width

        Rectangle {
            width: KanteStyle.lineWidth * 2
            height: page.floorH * 0.7
            color: KanteStyle.stageTextColor
        }
        Text {
            textFormat: Text.PlainText
            x: KanteStyle.unit(8)
            y: page.floorH * 0.5
            text: KanteStyle.caps(modelData.name, font)
            color: KanteStyle.stageTextColor
            font: KanteStyle.labelFont()
        }
    }

    component House: Item {
        id: house
        required property var modelData
        required property int index
        readonly property real gain: page.loudness(modelData)
        readonly property real edge: street.width / 2 + modelData.x - page.pos - page.houseW / 2
        readonly property real bodyW: page.houseW - page.floorH * 0.25
        readonly property real bodyH: modelData.floors * page.floorH + page.floorH * 0.5
        readonly property color glow: KanteStyle.stageLabelColor(modelData.color)
        // Brightness of the lit window: the nearer, the brighter; the beat and the level flicker it.
        readonly property real shine: page.chosen === index ? 1 : Math.min(1, 0.65 + gain * (0.2 + 0.3 * page.kick + page.app.level))
        // Where the lit window's centre is in the house.
        readonly property real litX: page.floorH * (0.35 + 0.275 + modelData.lit % page.columns)
        readonly property real litY: page.floorH * (0.35 + 0.325 + Math.floor(modelData.lit / page.columns))

        x: edge
        y: page.groundY - bodyH
        width: bodyW
        height: bodyH
        visible: edge > -page.houseW && edge < street.width

        // The facade (shaders/fenster-house.frag).
        ShaderEffect {
            anchors.fill: parent
            property real time: page.time
            property real wUnits: house.bodyW / page.floorH
            property real hUnits: house.bodyH / page.floorH
            property real cols: page.columns
            property real floors: house.modelData.floors
            property real lit: house.modelData.lit
            property real seed: house.modelData.seed
            property real shine: house.shine
            property real kick: page.kick
            property real level: page.app.level
            property color wall: page.wallColor
            property color glass: page.glassColor
            property color glow: house.glow
            property color warm: page.lampColor
            fragmentShader: "qrc:/klang/shaders/fenster-house.frag.qsb"
        }

        // Light on the wet road below the lit window (shaders/fenster-spill.frag).
        ShaderEffect {
            readonly property real span: page.houseW * 2
            x: house.width / 2 - span / 2
            y: house.height
            width: span
            height: stage.height - page.groundY
            visible: house.gain > 0.01
            property real time: page.time
            property real spot: (house.litX / span) + 0.5 - house.width / 2 / span
            property real shine: house.shine
            property real kick: page.kick
            property real aspect: width / Math.max(1, height)
            property color glow: house.glow
            fragmentShader: "qrc:/klang/shaders/fenster-spill.frag.qsb"
        }

        // Sound rings show how far the window carries.
        Item {
            x: house.litX - width / 2
            y: house.litY - height / 2
            width: page.floorH * 0.55
            height: page.floorH * 0.65

            Repeater {
                model: 3
                delegate: Rectangle {
                    required property int index
                    readonly property real size: page.floorH * (0.9 + index * 0.55) * (1 + 0.08 * page.kick)
                    anchors.centerIn: parent
                    width: size
                    height: size
                    radius: KanteStyle.themed ? 0 : size / 2
                    color: "transparent"
                    border.width: KanteStyle.lineWidth
                    border.color: KanteStyle.tint(house.glow, 0.1 + house.gain * 0.5)
                }
            }
        }

        KanteHoverTip {
            text: house.modelData.album.name + "\n" + house.modelData.album.artist
                + (house.modelData.album.year ? " · " + house.modelData.album.year : "")
        }
    }
}
