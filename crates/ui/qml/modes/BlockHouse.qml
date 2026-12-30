import QtQuick
import Kante
import ".."
import "block.js" as Block

// The house under its sky: the roof, the storeys, the ground floor. Only the storeys in
// sight exist, so only their covers are asked for. The arrows walk the windows.
FocusScope {
    id: house

    /** The Block page. */
    required property var host

    readonly property bool wide: width >= Block.STAIR_FROM
    readonly property real signWidth: KanteStyle.unit(wide ? 52 : 34)
    readonly property real pipeWidth: KanteStyle.unit(wide ? 20 : 10)
    // Sky left beside the house, so that it stands somewhere.
    readonly property real air: KanteStyle.unit(wide ? 28 : 0)

    readonly property var floors: Block.floors(host.albums)
    readonly property var fit: Block.fit(floors, width - 2 * air, height, signWidth + pipeWidth)
    readonly property var storeys: Block.storeys(floors, fit.columns)
    readonly property string firstId: storeys.length > 0 ? Block.walk(storeys, "", "home") : ""
    readonly property real cell: fit.cell
    readonly property real storeyHeight: Math.round(cell * Block.STOREY)
    // The stairwell climbs behind this many windows.
    readonly property int stairAt: Math.ceil(fit.columns / 2)
    // 0 by day, 1 by night.
    readonly property real night: host.hour < 6 || host.hour >= 21 ? 1
        : host.hour < 9 ? (9 - host.hour) / 3 : host.hour > 17 ? (host.hour - 17) / 4 : 0

    // "90er", "90s"; where there is no room for the whole year.
    function decadeShort(decade) {
        var two = String(decade).slice(2)
        return host.t(two + "er", two + "s")
    }

    function has(id) {
        return id !== "" && Block.find(storeys, id) !== null
    }

    function placeX(col) {
        return signWidth + col * cell + (col >= stairAt ? fit.stair : 0)
    }

    // Scrolls the storey of `id` into sight.
    function show(id) {
        var at = Block.find(storeys, id)
        if (!at) {
            return
        }
        view.currentIndex = at.row
        // The first and last storey take the roof and the door along.
        if (at.row === 0) {
            view.positionViewAtBeginning()
        } else if (at.row === storeys.length - 1) {
            view.positionViewAtEnd()
        } else {
            view.positionViewAtIndex(at.row, ListView.Contain)
        }
    }

    // After the house changed its shape: the window chosen, else the roof.
    function settle() {
        if (host.picked !== "" && has(host.picked)) {
            show(host.picked)
        } else {
            view.positionViewAtBeginning()
        }
    }

    function walk(dir) {
        host.picked = Block.walk(storeys, host.selected, dir)
        host.keyed = true
        show(host.picked)
    }

    Keys.onPressed: function (event) {
        var dirs = {}
        dirs[Qt.Key_Left] = "left"
        dirs[Qt.Key_Right] = "right"
        dirs[Qt.Key_Up] = "up"
        dirs[Qt.Key_Down] = "down"
        dirs[Qt.Key_Home] = "home"
        dirs[Qt.Key_End] = "end"
        if (dirs[event.key]) {
            walk(dirs[event.key])
            event.accepted = true
            return
        }
        if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) {
            return
        }
        var at = Block.find(storeys, host.selected)
        if (at && !event.isAutoRepeat) {
            host.keyed = true
            host.press(storeys[at.row].places[at.col])
        }
        event.accepted = true
    }

    // Under each shader its plain colour, for where shaders are not drawn.
    Rectangle {
        anchors.fill: parent
        color: Qt.tint("#8fa9bd", Qt.rgba(0.04, 0.04, 0.12, house.night * 0.9))
    }
    ShaderEffect {
        anchors.fill: parent
        property size pixels: Qt.size(width, height)
        property real hour: house.host.hour
        property real unit: KanteStyle.unit(1)
        fragmentShader: "qrc:/klang/shaders/block-sky.frag.qsb"
    }

    KanteListView {
        id: view
        focus: true
        x: Math.round((house.width - width) / 2)
        anchors.bottom: parent.bottom
        width: Block.houseWidth(house.fit, house.signWidth + house.pipeWidth)
        // A small house stands on the ground; a tall one is scrolled.
        height: Math.min(house.height, Block.houseHeight(house.floors, house.fit))
        cacheBuffer: 0
        highlightFollowsCurrentItem: false
        keyNavigationEnabled: false
        model: house.storeys
        // The house has keys and a focus of its own.
        Wheel {
            target: view
            keys: false
            follows: false
        }
        onHeightChanged: Qt.callLater(house.settle)

        header: BlockRoof {
            width: view.width
            height: Math.round(house.cell * Block.ROOF)
        }
        footer: BlockGround {
            host: house.host
            width: view.width
            height: Math.round(house.cell * Block.GROUND)
            night: house.night
        }

        delegate: FocusScope {
            id: storey
            required property var modelData
            required property int index
            width: view.width
            height: house.storeyHeight

            Rectangle {
                anchors.fill: parent
                color: Qt.darker("#4a2a1d", 1 + house.night)
            }
            ShaderEffect {
                anchors.fill: parent
                property size pixels: Qt.size(width, height)
                property real course: storey.index * height
                property real night: house.night
                property real unit: KanteStyle.unit(1)
                fragmentShader: "qrc:/klang/shaders/block-wall.frag.qsb"
            }

            // The ledge between two storeys.
            Rectangle {
                width: parent.width
                height: KanteStyle.unit(4)
                anchors.bottom: parent.bottom
                color: "#6d5444"
                Rectangle {
                    width: parent.width
                    height: 1
                    color: "#b89a78"
                }
            }

            // Further storeys of a decade: its number small, so that a scrolled house still says
            // where one is.
            Text {
                textFormat: Text.PlainText
                visible: !storey.modelData.sign && storey.modelData.decade !== Block.ATTIC
                width: house.signWidth
                height: parent.height
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: house.decadeShort(storey.modelData.decade)
                color: "#e9d9bb"
                opacity: 0.45
                font.family: KanteStyle.smallFont.family
                font.pixelSize: KanteStyle.unit(11)
                Accessible.ignored: true
            }

            // The decade, painted on the wall.
            Text {
                textFormat: Text.PlainText
                objectName: "sign-" + storey.modelData.decade
                visible: storey.modelData.sign
                width: house.signWidth
                height: parent.height
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: storey.modelData.decade === Block.ATTIC ? house.host.t("ohne\nJahr", "no\nyear")
                    : house.wide ? String(storey.modelData.decade) : house.decadeShort(storey.modelData.decade)
                color: "#e9d9bb"
                style: Text.Raised
                styleColor: "#1b100b"
                rotation: storey.modelData.decade === Block.ATTIC || !house.wide ? 0 : -90
                font.family: KanteStyle.smallFont.family
                font.pixelSize: KanteStyle.unit(house.wide ? 17 : 11)
                font.bold: true
                Accessible.role: Accessible.Heading
                Accessible.name: storey.modelData.decade === Block.ATTIC ? house.host.t("Dachboden: ohne Jahr", "Attic: no year")
                    : house.host.t("Jahrzehnt ", "Decade ") + storey.modelData.decade
            }

            // The stairwell: its light burns on every landing.
            Item {
                visible: house.fit.stair > 0
                x: house.signWidth + house.stairAt * house.cell
                width: house.fit.stair
                height: parent.height

                Rectangle {
                    anchors { fill: parent; leftMargin: parent.width * 0.14; rightMargin: parent.width * 0.14 }
                    color: "#2a1b14"
                }
                Rectangle {
                    x: parent.width * 0.3
                    y: parent.height * 0.16
                    width: parent.width * 0.4
                    height: parent.height * 0.58
                    gradient: Gradient {
                        GradientStop { position: 0; color: "#f7d58a" }
                        GradientStop { position: 1; color: "#8a5526" }
                    }
                    opacity: house.host.silent ? 0.25 : 0.45 + 0.4 * house.night

                    Rectangle { x: parent.width / 2; width: 2; height: parent.height; color: "#2a1b14" }
                    Rectangle { y: parent.height * 0.35; width: parent.width; height: 2; color: "#2a1b14" }
                    // The banister behind the glass.
                    Rectangle {
                        y: parent.height * 0.68
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: parent.width * 1.15
                        height: 2
                        color: "#2a1b14"
                        rotation: storey.index % 2 ? 24 : -24
                    }
                }
            }

            // The drain pipe at the corner.
            Rectangle {
                x: parent.width - house.pipeWidth * 0.7
                width: Math.max(3, house.pipeWidth * 0.32)
                height: parent.height
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "#7d6c5e" }
                    GradientStop { position: 1; color: "#2b211c" }
                }
                Rectangle {
                    y: parent.height * 0.5
                    x: -2
                    width: parent.width + 4
                    height: KanteStyle.unit(3)
                    color: "#1b120e"
                }
            }

            Repeater {
                model: storey.modelData.places
                delegate: Loader {
                    id: place
                    required property var modelData
                    required property int index
                    readonly property int flat: Block.hash(storey.modelData.decade, storey.modelData.row, index)
                    x: house.placeX(index)
                    width: house.cell
                    height: house.storeyHeight
                    focus: modelData !== null && house.host.selected === modelData.id
                    sourceComponent: modelData !== null ? home : empty

                    Component {
                        id: home
                        BlockWindow {
                            host: house.host
                            album: place.modelData
                            seed: place.flat >>> 0
                        }
                    }
                    Component {
                        id: empty
                        BlockFlat {
                            seed: place.flat >>> 0
                            kind: Block.flatKind(place.flat >>> 0)
                            night: house.night
                            dimmed: house.host.silent
                        }
                    }
                }
            }
        }
    }

    // Street furniture beside the house, where there is sky enough.
    readonly property real beside: (width - view.width) / 2

    // The blade sign on the right corner; it goes up and down with the house.
    Rectangle {
        visible: house.beside >= width + KanteStyle.unit(4)
        x: view.x + view.width
        y: view.y + Math.round(house.cell * (Block.ROOF + 0.3)) - (view.contentY - view.originY)
        width: KanteStyle.unit(26)
        height: letters.height + KanteStyle.unit(16)
        color: "#171019"
        border.width: 1
        border.color: KanteStyle.stageLabelColor("cyan")

        Column {
            id: letters
            anchors.centerIn: parent
            Repeater {
                model: ["K", "L", "A", "N", "G"]
                delegate: Text {
                    textFormat: Text.PlainText
                    required property string modelData
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: modelData
                    color: KanteStyle.stageLabelColor("cyan")
                    style: Text.Outline
                    styleColor: Qt.rgba(color.r, color.g, color.b, 0.3)
                    font.family: KanteStyle.smallFont.family
                    font.pixelSize: KanteStyle.unit(15)
                    font.bold: true
                }
            }
        }
    }

    // A street lamp on the left.
    Item {
        visible: house.beside >= KanteStyle.unit(60)
        x: view.x - KanteStyle.unit(48)
        anchors.bottom: parent.bottom
        width: KanteStyle.unit(30)
        height: Math.round(house.cell * 1.7)

        ShaderEffect {
            anchors.horizontalCenter: parent.horizontalCenter
            y: -height / 2
            width: KanteStyle.unit(110)
            height: width
            property real strength: 0.75 * house.night
            property color tone: "#ffc56a"
            fragmentShader: "qrc:/klang/shaders/block-glow.frag.qsb"
        }
        Rectangle {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom }
            width: KanteStyle.unit(4)
            height: parent.height
            color: "#141017"
        }
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: KanteStyle.unit(18)
            height: KanteStyle.unit(9)
            color: Qt.tint("#d5ccba", Qt.rgba(1, 0.85, 0.55, house.night))
            topLeftRadius: width / 2
            topRightRadius: width / 2
        }
    }

    onStoreysChanged: Qt.callLater(settle)
}
