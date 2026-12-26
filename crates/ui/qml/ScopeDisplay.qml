import QtQuick
import QtQuick.Shapes
import Kante
import "scope.js" as Scope

// An oscilloscope: the mean of left and right over 8 ms (less above 48 kHz), beginning where it rises through zero,
// so a steady tone stands still.
//
//    1 │    ╭╮      ╭╮
//    0 │───╯──╲────╱──╲───
//   -1 │       ╰──╯    ╰──
//      0      2      4   ms
SampleDisplay {
    id: display

    /** The curve, -1..1; empty at rest. */
    property var trace: []
    // How high it still stands, on the way to rest.
    property real held: 1
    readonly property real milliseconds: Scope.seconds(rate) * 1000
    /** Where the time is marked, ms. */
    readonly property var marks: Scope.marks(milliseconds)
    /** Seconds the curve takes to sink. */
    readonly property real sink: 0.15

    Accessible.name: names.oscilloscope
    DisplayNames { id: names }

    function show(samples) {
        held = 1
        trace = Scope.trace(samples, trace)
        draw()
    }
    function draw() {
        var line = []
        var count = trace.length || 2
        for (var i = 0; i < count; i++) {
            var value = trace.length ? trace[i] * held : 0
            line.push(Qt.point(plot.width * i / (count - 1), plot.yOf(value)))
        }
        stroke.path = line
    }

    onStep: function (seconds, sound) {
        if (sound === LiveDisplay.Step.Resting) {
            held *= Math.exp(-seconds / sink)
            draw()
            return
        }
        var samples = fresh()
        if (samples) {
            show(samples)
        }
    }
    onRest: {
        trace = []
        draw()
    }
    onPose: show(Scope.posed())

    Item {
        id: plot
        objectName: "plot"
        x: display.gutter
        width: parent.width - x
        height: parent.height - display.foot
        // Full scale stays clear of the edges, and so do its marks.
        readonly property real pad: KanteStyle.unit(6)
        function yOf(value) { return height / 2 - value * (height / 2 - pad) }
        onWidthChanged: display.draw()
        onHeightChanged: display.draw()

        Repeater {
            model: levels.model
            Rectangle {
                required property int modelData
                y: Math.round(plot.yOf(modelData))
                width: plot.width
                height: KanteStyle.borderWidth
                color: KanteStyle.ruleColor
            }
        }
        Shape {
            anchors.fill: parent
            ShapePath {
                strokeColor: KanteStyle.accentColor
                strokeWidth: KanteStyle.lineWidth
                fillColor: "transparent"
                joinStyle: ShapePath.RoundJoin
                PathPolyline { id: stroke }
            }
        }

        HoverHandler { id: hover }
        KanteHoverTip {
            // What the curve shows under the pointer.
            readonly property real share: Math.max(0, Math.min(1, hover.point.position.x / plot.width))
            readonly property int at: Math.round(share * (display.trace.length - 1))
            text: (share * display.milliseconds).toFixed(1) + " ms"
                + (display.trace.length ? " · " + Scope.signed(display.trace[at]) : "")
        }
    }

    Repeater {
        id: levels
        model: [1, 0, -1]
        DisplayMark {
            required property int modelData
            text: modelData
            x: display.gutter - width - KanteStyle.unit(4)
            y: plot.yOf(modelData) - height / 2
        }
    }
    Repeater {
        model: display.marks
        DisplayMark {
            required property real modelData
            text: modelData
            x: display.gutter + plot.width * modelData / display.milliseconds - (modelData ? width / 2 : 0)
            anchors.bottom: parent.bottom
        }
    }
    DisplayMark {
        text: "ms"
        anchors.right: parent.right
        anchors.bottom: parent.bottom
    }

    // Before the first report the line is there all the same.
    Component.onCompleted: draw()
}
