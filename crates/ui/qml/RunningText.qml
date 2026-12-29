import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Effects
import QtQuick.Window
import org.kde.kirigami as Kirigami
import Kante

// One line that runs to and fro where it does not fit its place, soft at the edge it goes
// out by. For Kante, once a second app needs it.
//
//   |The name of a long so░|  waits ─▶ runs to its end ─▶ waits ─▶ runs back
//
// It stands where it fits, out of sight, under the pointer or a finger, and with reduced
// motion (then cut with "…", the whole name in the tooltip). Standing, it draws nothing.
Item {
    id: line

    property string text: ""
    property alias font: label.font
    property alias color: label.color
    /** False where the page has scrolled it away. */
    property bool inSight: true
    /** False while another line runs: two at once are restless. */
    property bool allowed: true
    /** How long it waits at either end. */
    property int pauseMs: 2500
    /** Milliseconds a pixel of the way takes, on average: eased, slow at both ends. */
    property real pace: 32
    /** Back at its start after a way there and back. */
    signal rested()

    /** How far the text is gone to the left. */
    property real offset: 0
    readonly property real overflow: Math.max(0, Math.ceil(label.implicitWidth - width))
    readonly property bool cut: width > 0 && overflow > 0
    readonly property bool moves: KanteStyle.motion && Kirigami.Units.longDuration > 0
    readonly property bool shown: Window.visibility !== Window.Hidden && Window.visibility !== Window.Minimized
    readonly property bool running: cut && moves && allowed && inSight && visible && shown
    readonly property bool touched: pointer.hovered || finger.active
    readonly property bool elided: cut && !moves
    /** The whole text is told: it is cut and will not run. */
    readonly property bool hint: elided && pointer.hovered

    implicitWidth: label.implicitWidth
    implicitHeight: label.implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: text
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hint

    function rewind() {
        way.stop()
        offset = 0
        if (running) {
            way.start()
        }
    }
    onRunningChanged: rewind()
    onOverflowChanged: rewind()
    onTextChanged: rewind()
    Component.onCompleted: rewind()

    HoverHandler { id: pointer }
    PointHandler { id: finger }

    SequentialAnimation {
        id: way
        // One way there and back, then anew: an endless loop went on after a `stop()` from
        // within it, once it had been started anew while running.
        onFinished: {
            line.rested()
            line.rewind()
        }
        paused: running && line.touched

        PauseAnimation { duration: line.pauseMs }
        NumberAnimation {
            target: line
            property: "offset"
            from: 0
            to: line.overflow
            duration: line.overflow * line.pace
            easing.type: Easing.InOutSine
        }
        PauseAnimation { duration: line.pauseMs }
        NumberAnimation {
            target: line
            property: "offset"
            to: 0
            duration: line.overflow * line.pace
            easing.type: Easing.InOutSine
        }
    }

    // The software renderer draws no effects: there the edge stays hard.
    readonly property bool soft: cut && !elided && GraphicsInfo.api !== GraphicsInfo.Software
    readonly property real fade: Math.min(KanteStyle.unit(24), width / 4)

    Item {
        anchors.fill: parent
        clip: line.cut
        layer.enabled: line.soft
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: edges
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1
        }

        QQC2.Label {
            id: label
            x: -line.offset
            width: line.elided ? line.width : implicitWidth
            height: line.height
            text: line.text
            textFormat: Text.PlainText
            elide: line.elided ? Text.ElideRight : Text.ElideNone
            Accessible.ignored: true
        }
    }

    // The mask: opaque, fading out at an edge the text goes past. Comes in over the first
    // pixels of the way, so nothing flicks.
    Rectangle {
        id: edges
        anchors.fill: parent
        visible: false
        layer.enabled: line.soft
        readonly property real share: line.width > 0 ? line.fade / line.width : 0
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop {
                position: 0
                color: Qt.rgba(1, 1, 1, line.fade > 0 ? 1 - Math.min(1, line.offset / line.fade) : 1)
            }
            GradientStop { position: edges.share; color: "white" }
            GradientStop { position: 1 - edges.share; color: "white" }
            GradientStop {
                position: 1
                color: Qt.rgba(1, 1, 1, line.fade > 0 ? 1 - Math.min(1, (line.overflow - line.offset) / line.fade) : 1)
            }
        }
    }
}
