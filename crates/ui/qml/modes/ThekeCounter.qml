import QtQuick
import QtQuick.Shapes
import Kante
import ".."

// What stands on the counter, on the 600 by 620 board: the turntable with its record, the
// cup, and the sleeve of the record on.
Item {
    id: things

    /** The KlangApp object. */
    property var app
    /** The `cover` of what sounds; null: no sleeve out. */
    property var art: null
    /** The record turns, and whether that may be shown moving. */
    property bool turning: false
    property bool motion: true
    /** A song is on: the arm rests on the record. */
    property bool loaded: false

    readonly property color wood: "#47291c"
    readonly property color cream: "#e8dcc4"
    // One turn of a long-playing record.
    readonly property int turnMs: 1800

    width: 600
    height: 620

    // The turntable.
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ThekeInk { tone: things.wood; d: "M20 506 L42 492 L206 492 L222 506 Z" }
        ThekeInk { tone: "#2c1811"; d: "M20 506 L222 506 L222 532 L20 532 Z" }
        ThekeInk { tone: "#120c0a"; d: "M48 499 a66 14 0 1 0 132 0 a66 14 0 1 0 -132 0" }
    }
    // The record lies flat: a turning disc, squashed.
    Item {
        x: 54
        y: 439
        width: 120
        height: 120
        transform: Scale { origin.y: 60; origin.x: 60; yScale: 0.19 }
        visible: things.loaded

        Rectangle {
            id: disc
            objectName: "disc"
            anchors.fill: parent
            radius: width / 2
            color: "#1b1413"
            border.width: 3
            border.color: "#3b302c"

            Repeater {
                model: [14, 30]
                Rectangle {
                    required property int modelData
                    anchors.fill: parent
                    anchors.margins: modelData
                    radius: width / 2
                    color: "transparent"
                    border.width: 2
                    border.color: "#342a27"
                }
            }
            Rectangle {
                anchors.centerIn: parent
                width: 44
                height: 44
                radius: 22
                color: "#c4471a"

                Rectangle { x: 6; y: 19; width: 16; height: 6; color: things.cream }
            }
            // A glint that shows the turning.
            Rectangle { x: 56; y: 6; width: 8; height: 30; color: "#6b5b54"; opacity: 0.7 }

            RotationAnimator on rotation {
                from: 0
                to: 360
                duration: things.turnMs
                loops: Animation.Infinite
                running: things.turning && things.motion
            }
        }
    }
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ThekeInk { tone: things.cream; d: "M192 488 a8 8 0 1 0 16 0 a8 8 0 1 0 -16 0" }
        ThekeInk { line: 4; tone: things.cream; d: things.loaded ? "M200 486 L188 470 L146 494" : "M200 486 L214 498 L212 522" }
        ThekeInk { tone: things.turning ? KanteStyle.stageLabelColor("yellow") : "#5a443a"; d: "M34 520 a4 4 0 1 0 8 0 a4 4 0 1 0 -8 0" }

    }
    // The cup.
    Shape {
        width: parent.width
        height: parent.height
        preferredRendererType: Shape.CurveRenderer
        ThekeInk { tone: things.cream; d: "M500 482 L546 482 L542 526 Q523 532 504 526 Z" }
        ThekeInk { tone: "#bfb096"; d: "M532 482 L546 482 L542 526 Q536 529 530 529 Z" }
        ThekeInk { line: 7; tone: things.cream; d: "M546 490 Q566 490 564 503 Q562 516 543 514" }
        ThekeInk { tone: "#3a2116"; d: "M500 482 a23 4 0 1 0 46 0 a23 4 0 1 0 -46 0" }
    }
    // Steam, rising while music plays.
    Shape {
        id: steam
        width: parent.width
        height: parent.height
        preferredRendererType: Shape.CurveRenderer
        opacity: 0.4
        ThekeInk { line: 3.5; tone: "#fbf1c7"; d: "M514 470 q-9 -13 0 -26 t0 -26 M532 470 q9 -13 0 -26 t0 -22" }

        SequentialAnimation on opacity {
            running: things.turning && things.motion
            loops: Animation.Infinite
            NumberAnimation { from: 0.4; to: 0.15; duration: 1800; easing.type: Easing.InOutSine }
            NumberAnimation { from: 0.15; to: 0.4; duration: 1800; easing.type: Easing.InOutSine }
        }
    }

    // The sleeve leans on the counter with the real cover.
    Item {
        objectName: "sleeve"
        x: 418
        y: 456
        width: 76
        height: 76
        rotation: 6
        visible: things.art !== null && things.art !== undefined

        Rectangle { x: -3; y: -3; width: 82; height: 82; color: things.cream }
        Cover {
            anchors.fill: parent
            app: things.app
            art: things.art
            pixels: 160
            cut: 0
        }
    }
}
