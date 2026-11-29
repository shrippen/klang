import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import ".."

// Offene Fenster: a night street seen from the side. Houses are albums, sorted from still
// (left) to loud (right); the person walks, and the songs of the two houses on either side
// are heard together, by distance (app.blend). Walking starts sound on the first interaction.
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
    readonly property real mixStep: 0.02 // ratio change that is worth a new blend call
    readonly property int mixInterval: 80
    readonly property real actOffset: 0.15 // the screenshot walk stops just beside a house
    readonly property real startHouse: 2.5 // where the walk begins, in houses from the left end
    readonly property real keyStep: 0.35 // house widths per arrow key press
    readonly property real wheelStep: 0.5 // house widths per wheel notch
    readonly property int wheelNotch: 120
    readonly property real overshoot: 0.4 // house widths walkable beyond the ends

    // Street geometry follows the stage height, so it fits 700x600 as well as 1100x760.
    readonly property real floorH: stage.height * 0.115
    readonly property real houseW: floorH * housePerFloor
    readonly property real groundY: stage.height * 0.74

    property var houses: []
    property real pos: 0
    property bool started: false
    property bool acted: false
    property string mixKey: ""
    property real kick: 0

    readonly property real endPos: (houses.length - 1) * houseW
    readonly property int leftIndex: Math.max(0, Math.min(houses.length - 2, Math.floor(pos / houseW)))
    readonly property real ratio: Math.max(0, Math.min(1, (pos - leftIndex * houseW) / houseW))
    readonly property int nearIndex: ratio < 0.5 ? leftIndex : Math.min(houses.length - 1, leftIndex + 1)
    readonly property var nearHouse: houses.length > 0 ? houses[nearIndex] : null
    readonly property bool hearing: started && nearHouse !== null && loudness(nearHouse) > audible
    readonly property var heard: hearing ? heardSong() : null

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
        var shelf = JSON.parse(app.shelf)
        var energy = {}
        JSON.parse(app.catalog).forEach(function (s) { energy[s.id] = s.energy })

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

    // Plays the two songs on either side of the person, balanced by where they stand.
    function mix() {
        if (!started || houses.length < 2) {
            return
        }
        var a = houses[leftIndex].album.songs[0].id
        var b = houses[leftIndex + 1].album.songs[0].id
        var r = Math.round(Math.max(0, Math.min(1, ratio)) / mixStep) * mixStep
        var key = a + "|" + b + "|" + r.toFixed(2)
        if (key === mixKey) {
            return
        }
        mixKey = key
        app.blend(a, b, r)
    }

    Component.onCompleted: {
        app.loadShelf("random", albumCount)
        app.loadCatalog(catalogCount)
        street.forceActiveFocus()
    }

    Connections {
        target: page.app
        function onShelfChanged() { page.build() }
        function onCatalogChanged() { page.build() }
        function onBeatsChanged() { kickAnim.restart() }
    }

    Timer {
        interval: page.mixInterval
        running: page.started
        repeat: true
        onTriggered: page.mix()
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

                // Ground.
                Rectangle {
                    y: page.groundY
                    width: parent.width
                    height: parent.height - page.groundY
                    color: KanteStyle.tint(KanteStyle.stageTextColor, KanteStyle.washLevel)
                }

                Repeater {
                    model: page.houses
                    delegate: House {}
                }

                Repeater {
                    model: page.signs
                    delegate: Sign {}
                }

                // The person: a small figure under the lamp, in the middle.
                Rectangle {
                    x: street.width / 2 - width / 2
                    y: page.groundY - height
                    width: page.floorH * 0.14
                    height: page.floorH * 0.55
                    color: KanteStyle.stageTextColor
                }
                Rectangle {
                    x: street.width / 2 - width / 2
                    y: page.groundY - page.floorH * 0.8
                    width: page.floorH * 0.24
                    height: width
                    radius: KanteStyle.markerRadius
                    color: KanteStyle.stageTextColor
                }
            }

            // Axis: which way is still, which loud.
            Text {
                anchors { top: parent.top; left: parent.left; margins: KanteStyle.unit(12) }
                text: "← " + page.t("still", "quiet")
                color: KanteStyle.stageTextColor
                font: KanteStyle.labelFont()
            }
            Text {
                anchors { top: parent.top; right: parent.right; margins: KanteStyle.unit(12) }
                text: page.t("laut", "loud") + " →"
                color: KanteStyle.stageTextColor
                font: KanteStyle.labelFont()
            }
        }

        // What is heard, and the key to the picture.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            QQC2.Label {
                Layout.fillWidth: true
                text: KanteStyle.caps(!page.started ? page.t("Geh die Straße entlang", "Walk down the street")
                    : page.heard ? page.heard.title
                    : page.t("Zwischen zwei Häusern", "Between two houses"), font)
                font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
                color: KanteStyle.textColor
                elide: Text.ElideRight
            }
            QQC2.Label {
                Layout.fillWidth: true
                text: !page.started ? page.t("ziehen, wischen oder Pfeiltasten", "drag, swipe or arrow keys")
                    : page.heard ? page.heard.artist + " · " + page.t("aus »", "from “") + page.nearHouse.album.name + page.t("«", "”")
                    : page.t("von beiden Seiten ein wenig", "a little from both sides")
                color: KanteStyle.mutedTextColor
                elide: Text.ElideRight
            }
            KanteLegend {
                Layout.fillWidth: true
                model: [
                    { color: KanteStyle.labelColor("yellow"), text: page.t("Fenster: ein Album, leuchtet im Takt", "Window: one album, lit to the beat") },
                    { color: KanteStyle.stageColor, text: page.t("Haus: Albums, nach Energie geordnet", "House: albums, ordered by energy") }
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
        readonly property real shine: Math.min(1, 0.65 + gain * (0.2 + 0.3 * page.kick + page.app.level))

        x: edge
        y: page.groundY - bodyH
        width: bodyW
        height: bodyH
        visible: edge > -page.houseW && edge < street.width

        Rectangle {
            anchors.fill: parent
            color: KanteStyle.tint(KanteStyle.stageTextColor, KanteStyle.fillLevel)
        }

        Repeater {
            model: house.modelData.floors * page.columns
            delegate: Rectangle {
                required property int index
                readonly property bool lit: index === house.modelData.lit
                readonly property real cell: page.floorH
                x: page.floorH * 0.35 + (index % page.columns) * page.floorH
                y: page.floorH * 0.35 + Math.floor(index / page.columns) * page.floorH
                width: cell * 0.55
                height: cell * 0.65
                color: lit ? KanteStyle.stageTextColor : KanteStyle.tint(KanteStyle.stageTextColor, KanteStyle.washLevel)
                border.width: lit ? KanteStyle.lineWidth * 3 : 0
                border.color: house.glow
                opacity: lit ? house.shine : 1

                // Sound rings show how far the window carries.
                Repeater {
                    model: lit ? 3 : 0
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
        }

        KanteHoverTip {
            text: house.modelData.album.name + "\n" + house.modelData.album.artist
                + (house.modelData.album.year ? " · " + house.modelData.album.year : "")
        }
    }
}
