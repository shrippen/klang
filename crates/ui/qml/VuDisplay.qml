import QtQuick
import QtQuick.Shapes
import Kante
import "displays.js" as Displays
import "visual.js" as Sound

// A VU meter: a needle over a scale, red from 0 VU up. Only the needle moves.
//
//    -20    -10  -5  0  +3
//      ╲_____________╱
//              ╲  needle, its pivot below the picture
LiveDisplay {
    id: display

    /** The needle's way, 0 at the left end to 1 at the right. */
    property real deflection: 0
    // [way, speed] of the needle.
    property var needle: [0, 0]

    // The scale's half opening, in degrees from upright.
    readonly property real spread: 45
    readonly property real headroom: KanteStyle.unit(20)
    readonly property real radius: Math.min(height * 1.8, width / 2)
    readonly property real tick: KanteStyle.unit(7)

    clip: true
    Accessible.name: names.vu
    DisplayNames { id: names }

    function degrees(share) { return (2 * share - 1) * spread }
    function xAt(share, r) { return width / 2 + r * Math.sin(degrees(share) * Math.PI / 180) }
    function yAt(share, r) { return headroom + radius - r * Math.cos(degrees(share) * Math.PI / 180) }

    onStep: function (seconds, sound) {
        var level = sound === LiveDisplay.Step.Playing && app ? app.level : 0
        deflection = Sound.clamp(Displays.ballistics(needle, Displays.vuDeflection(level), seconds))
    }
    onRest: {
        needle = [0, 0]
        deflection = 0
    }
    onPose: {
        deflection = Displays.vuDeflection(Sound.POSED_LEVEL)
        needle = [deflection, 0]
    }

    component Arc: ShapePath {
        property real from: 0
        property real to: 1
        fillColor: "transparent"
        strokeWidth: KanteStyle.lineWidth
        capStyle: ShapePath.FlatCap
        PathAngleArc {
            centerX: display.width / 2
            centerY: display.headroom + display.radius
            radiusX: display.radius
            radiusY: display.radius
            // Qt counts from three o'clock.
            startAngle: display.degrees(from) - 90
            sweepAngle: display.degrees(to) - display.degrees(from)
        }
    }

    Shape {
        objectName: "plot"
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        Arc {
            strokeColor: KanteStyle.mutedTextColor
            to: Displays.vuShare(0)
        }
        Arc {
            strokeColor: KanteStyle.negativeTextColor
            from: Displays.vuShare(0)
        }
    }

    Repeater {
        model: [-20, -10, -7, -5, -3, 0, 3]
        Item {
            id: mark
            required property int modelData
            readonly property real share: Displays.vuShare(modelData)
            readonly property color tint: modelData >= 0 ? KanteStyle.negativeTextColor : KanteStyle.mutedTextColor

            Rectangle {
                width: KanteStyle.borderWidth
                height: display.tick
                x: display.xAt(mark.share, display.radius + height / 2) - width / 2
                y: display.yAt(mark.share, display.radius + height / 2) - height / 2
                rotation: display.degrees(mark.share)
                color: mark.tint
            }
            DisplayMark {
                // -7 and -3 stand too close to their neighbours for a figure.
                visible: mark.modelData !== -7 && mark.modelData !== -3
                text: (mark.modelData > 0 ? "+" : "") + mark.modelData
                x: display.xAt(mark.share, display.radius + display.tick * 2) - width / 2
                y: display.yAt(mark.share, display.radius + display.tick * 2) - height / 2
                color: mark.tint
            }
        }
    }
    // In the corner, where the needle never goes.
    DisplayMark {
        text: "VU"
        anchors.bottom: parent.bottom
    }

    Rectangle {
        width: KanteStyle.lineWidth
        height: display.radius
        x: display.width / 2 - width / 2
        y: display.headroom
        transformOrigin: Item.Bottom
        rotation: display.degrees(display.deflection)
        antialiasing: true
        color: KanteStyle.textColor
    }

    HoverHandler { id: hover }
    KanteHoverTip {
        text: "0 VU = " + Displays.VU_ZERO_DB + " dB"
    }
}
