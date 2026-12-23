import QtQuick
import Kante
import "block.js" as Block

// A flat without one of your records: a smaller window with a curtain, a plant, a cat,
// blinds, a lamp, a television or nothing, some with a balcony or a fan. Drawn once, it costs
// nothing after.
Item {
    id: flat

    /** "curtain", "plant", "cat", "blinds", "lamp", "tv" or "dark". */
    required property string kind
    // What this flat has of its own: cloth, a balcony, a fan.
    required property int seed
    required property real night
    required property bool dimmed

    // Somebody is home behind a curtain or with a cat: a low lamp, mostly after dusk.
    readonly property bool lamp: kind === "cat" || kind === "curtain" || kind === "lamp"
    readonly property bool balcony: (seed >>> 4) % 5 === 0
    readonly property bool fan: !balcony && (seed >>> 9) % 6 === 0
    readonly property color cloth: ["#6e3a2c", "#35524c", "#7d6330", "#4c3d60"][(seed >>> 6) % 4]
    readonly property color sky: Qt.tint("#8fa9bd", Qt.rgba(0.05, 0.06, 0.12, night * 0.92))
    readonly property color glow: kind === "tv" && !dimmed ? Qt.tint(sky, Qt.rgba(0.3, 0.55, 0.95, 0.6 * night))
        : Qt.tint(sky, Qt.rgba(0.85, 0.52, 0.22, lamp && !dimmed ? 0.55 * night : 0))

    Rectangle {
        id: frame
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(parent.height * 0.19)
        width: Math.round(parent.width * Block.GLASS * 0.8)
        height: Math.round(parent.width * Block.GLASS * 0.94)
        color: "#2b1a12"
    }

    Item {
        id: glass
        anchors { fill: frame; margins: KanteStyle.unit(3) }
        clip: true

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.darker(flat.glow, 1.5) }
                GradientStop { position: 1; color: flat.glow }
            }
        }

        Repeater {
            model: flat.kind === "curtain" ? [0, 1] : []
            delegate: Rectangle {
                required property int modelData
                width: glass.width * 0.4
                height: glass.height
                x: modelData === 0 ? 0 : glass.width - width
                bottomRightRadius: modelData === 0 ? width : 0
                bottomLeftRadius: modelData === 1 ? width : 0
                color: flat.cloth
            }
        }
        Repeater {
            model: flat.kind === "blinds" ? 7 : 0
            delegate: Rectangle {
                required property int index
                y: index * glass.height / 10
                width: glass.width
                height: glass.height / 16
                color: "#b7a488"
                opacity: 0.75 - 0.4 * flat.night
            }
        }
        // A shade on its cord.
        Item {
            visible: flat.kind === "lamp"
            anchors.fill: parent

            Rectangle { x: glass.width * 0.28; width: 1; height: glass.height * 0.26; color: "#140c09" }
            Rectangle {
                x: glass.width * 0.12
                y: glass.height * 0.24
                width: glass.width * 0.32
                height: glass.height * 0.14
                topLeftRadius: width / 2
                topRightRadius: width / 2
                color: "#140c09"
            }
            Rectangle {
                x: glass.width * 0.2
                y: glass.height * 0.38
                width: glass.width * 0.16
                height: glass.height * 0.04
                color: "#ffd98a"
                opacity: 0.4 + 0.6 * flat.night
            }
        }
        // A plant in its pot.
        Item {
            visible: flat.kind === "plant"
            anchors.fill: parent

            Repeater {
                model: [-48, -16, 18, 50]
                delegate: Rectangle {
                    required property int modelData
                    x: glass.width * 0.5 - width / 2 + modelData * glass.width * 0.004
                    y: glass.height * 0.42 + Math.abs(modelData) * glass.height * 0.002
                    width: glass.width * 0.14
                    height: glass.height * 0.4
                    radius: width / 2
                    rotation: modelData
                    color: "#2e4a2a"
                }
            }
            Rectangle {
                x: glass.width * 0.35
                y: glass.height * 0.76
                width: glass.width * 0.3
                height: glass.height * 0.24
                color: "#8a4a2e"
            }
        }
        // The cat, looking out.
        Item {
            visible: flat.kind === "cat"
            width: glass.width * 0.34
            height: glass.height * 0.55
            x: glass.width * 0.45
            y: glass.height - height

            Rectangle {
                y: parent.height * 0.42
                width: parent.width
                height: parent.height * 0.62
                radius: width / 2
                color: "#0d0807"
            }
            Repeater {
                model: [0.08, 0.5]
                delegate: Rectangle {
                    required property real modelData
                    x: parent.width * modelData + parent.width * 0.08
                    y: parent.height * 0.17
                    width: parent.width * 0.22
                    height: width
                    rotation: 45
                    color: "#0d0807"
                }
            }
            Rectangle {
                x: parent.width * 0.13
                y: parent.height * 0.2
                width: parent.width * 0.74
                height: width * 0.86
                radius: width / 2
                color: "#0d0807"
            }
            Rectangle {
                x: -parent.width * 0.35
                y: parent.height - height
                width: parent.width * 0.6
                height: KanteStyle.unit(3)
                radius: height / 2
                color: "#0d0807"
            }
        }
        Rectangle { x: Math.round(parent.width / 2); width: 1; height: parent.height; color: "#2b1a12" }
    }

    Rectangle {
        anchors { top: frame.bottom; horizontalCenter: frame.horizontalCenter }
        width: frame.width + KanteStyle.unit(8)
        height: KanteStyle.unit(4)
        color: "#8b715d"
    }
    // A fan box under the sill.
    Rectangle {
        visible: flat.fan
        anchors { top: frame.bottom; topMargin: KanteStyle.unit(5); right: frame.right }
        width: frame.width * 0.46
        height: width * 0.62
        color: "#9a968d"
        Rectangle {
            anchors.centerIn: parent
            width: parent.height * 0.76
            height: width
            radius: width / 2
            color: "#54504a"
        }
    }
    // An iron balcony.
    Item {
        visible: flat.balcony
        anchors { horizontalCenter: frame.horizontalCenter; bottom: frame.bottom; bottomMargin: -KanteStyle.unit(8) }
        width: Math.min(flat.width - KanteStyle.unit(6), frame.width * 1.5)
        height: frame.height * 0.42

        Rectangle { width: parent.width; height: KanteStyle.unit(3); color: "#120c0a" }
        Repeater {
            model: 9
            delegate: Rectangle {
                required property int index
                x: index * (parent.width - width) / 8
                width: KanteStyle.unit(2)
                height: parent.height
                color: "#120c0a"
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: KanteStyle.unit(5)
            color: "#7a6353"
        }
    }
    Rectangle {
        visible: flat.dimmed
        anchors.fill: frame
        color: "#07060c"
        opacity: 0.6
    }
}
