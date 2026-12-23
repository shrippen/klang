import QtQuick
import QtQuick.Shapes
import Kante

// The wall behind the counter: shelves of record spines and a yellow lamp. It fills any width.
Item {
    id: room

    /** Where the lamp hangs, and the size of one unit of the drawing. */
    property real lampX: width / 2
    property real unit: 1
    /** The counter's top, in this item: shelves stand above it. */
    property real counterY: height

    readonly property var spines: ["#8f3f2c", "#a9712a", "#4d5846", "#b9a282", "#4a3432", "#6d4c5e", "#2f4a48", "#7a2f26"]
    readonly property color wallTop: "#1d110f"
    readonly property color wallLow: "#4a2a1e"
    readonly property color board: "#160d0a"
    readonly property color boardEdge: "#7a4a2c"
    readonly property real spineW: 13 * unit
    readonly property real shelfH: 132 * unit
    readonly property int shelves: Math.max(1, Math.ceil(counterY / shelfH))

    // The same every time: a hash of the place, not chance.
    function dice(i) {
        var x = Math.sin(i * 127.1 + 31.7) * 43758.5453
        return x - Math.floor(x)
    }

    clip: true

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: room.wallTop }
            GradientStop { position: 1; color: room.wallLow }
        }
    }

    Repeater {
        model: room.shelves
        delegate: Item {
            id: shelf
            required property int index
            // Counted from the counter up.
            y: room.counterY - (index + 1) * room.shelfH + 34 * room.unit
            width: room.width
            height: room.shelfH

            Repeater {
                model: Math.ceil(room.width / room.spineW)
                delegate: Rectangle {
                    required property int index
                    readonly property int seed: shelf.index * 197 + index
                    readonly property real tall: (74 + room.dice(seed) * 26) * room.unit
                    // Gaps where a record is out, and a few leaning into them.
                    visible: room.dice(seed + 977) > 0.07
                    x: index * room.spineW
                    y: 112 * room.unit - tall
                    width: room.spineW - 2 * room.unit
                    height: tall
                    rotation: room.dice(seed + 978) < 0.08 ? -9 : 0
                    transformOrigin: Item.Bottom
                    color: room.spines[Math.floor(room.dice(seed + 5) * room.spines.length)]
                    opacity: 0.72

                    Rectangle {
                        y: parent.height * 0.18
                        width: parent.width
                        height: 3 * room.unit
                        visible: room.dice(parent.seed + 11) > 0.45
                        color: "#e8dcc4"
                        opacity: 0.45
                    }
                }
            }
            Rectangle {
                y: 112 * room.unit
                width: parent.width
                height: 12 * room.unit
                color: room.board

                Rectangle { width: parent.width; height: 2 * room.unit; color: room.boardEdge; opacity: 0.6 }
            }
        }
    }

    // The room beyond the lamp falls into the dark.
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#b0100908" }
            GradientStop { position: Math.max(0.05, Math.min(0.95, room.lampX / Math.max(1, room.width))); color: "#10100908" }
            GradientStop { position: 1; color: "#b0100908" }
        }
    }

    // A neon record on the wall, beside her.
    Item {
        x: Math.min(room.width - 70 * room.unit, room.lampX + 190 * room.unit)
        y: room.counterY - 330 * room.unit
        readonly property color glow: KanteStyle.stageLabelColor("cyan")

        Repeater {
            model: [{ r: 52, w: 12, a: 0.14 }, { r: 52, w: 4, a: 0.9 }, { r: 30, w: 2.5, a: 0.55 }, { r: 8, w: 4, a: 0.9 }]
            Rectangle {
                required property var modelData
                readonly property real side: (2 * modelData.r + modelData.w) * room.unit
                x: -side / 2
                y: -side / 2
                width: side
                height: side
                radius: side / 2
                color: "transparent"
                border.width: modelData.w * room.unit
                border.color: Qt.alpha(parent.glow, modelData.a)
            }
        }
    }

    Shape {
        x: room.lampX
        width: 1
        height: 1
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: room.unit; yScale: room.unit }

        // Its light, down to the counter.
        ShapePath {
            strokeWidth: -1
            strokeColor: "transparent"
            fillGradient: LinearGradient {
                x1: 0; y1: 66
                x2: 0; y2: 520
                GradientStop { position: 0; color: "#55ffc46a" }
                GradientStop { position: 1; color: "#00ffb24a" }
            }
            PathSvg { path: "M-48 66 L48 66 L230 560 L-230 560 Z" }
        }
        ThekeInk { line: 4; tone: "#0f0908"; d: "M0 -600 L0 26" }
        ThekeInk { tone: KanteStyle.stageLabelColor("yellow"); d: "M-56 66 L-30 24 L30 24 L56 66 Z" }
        ThekeInk { tone: "#c98a1e"; d: "M10 24 L30 24 L56 66 L26 66 Z" }
        ThekeInk { tone: "#fff0c2"; d: "M-56 66 L56 66 L50 73 L-50 73 Z" }
    }
}
