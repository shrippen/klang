import QtQuick
import QtQuick.Shapes
import Kante
import "displays.js" as Displays
import "visual.js" as Sound

// The level of the last 20 seconds in dB, as an area under a line; newest at the right. The
// line is redrawn with each new sample only; between two the picture slides.
LiveDisplay {
    id: display

    readonly property int floorDb: -48
    readonly property int seconds: 20
    // Twenty seconds on a few hundred pixels need no more.
    readonly property int interval: 100
    readonly property int samples: seconds * 1000 / interval
    /** Shares of the scale, newest last. */
    property var history: []
    /** The way to the next sample, 0..1. */
    property real phase: 0
    property int taken: 0
    /** Samples scrolled so far, fractions too. */
    readonly property real travel: taken + phase

    Accessible.name: names.loudness
    DisplayNames { id: names }

    onLost: {
        history = []
        draw()
    }
    onStep: function (seconds, sound) {
        phase += seconds * pace * 1000 / interval
        var share = history.length ? history[history.length - 1] : 0
        if (sound === LiveDisplay.Step.Playing) {
            share = Displays.share(Displays.db(app ? app.level : 0), floorDb)
        }
        if (phase < 1) {
            return
        }
        while (phase >= 1) {
            phase -= 1
            taken++
            history.push(share)
            // One more than seen: it leaves at the left edge.
            if (history.length > samples + 1) {
                history.shift()
            }
        }
        draw()
    }
    onPose: {
        var out = []
        for (var i = 0; i <= samples; i++) {
            out.push(Sound.clamp(0.62 + 0.18 * Math.sin(i / 17) + 0.16 * Math.sin(i / 5.3)
                                 + 0.14 * (Sound.hash(i) - 0.5)))
        }
        history = out
        draw()
    }

    // The newest sample a slot beyond the right edge: it slides in.
    function draw() {
        var line = []
        for (var i = 0; i < history.length; i++) {
            line.push(Qt.point(plot.width - (history.length - 1 - i) * plot.slot, plot.yOf(history[i])))
        }
        if (line.length < 2) {
            line = []
        }
        stroke.path = line
        area.path = line.length ? line.concat([Qt.point(plot.width, plot.height), Qt.point(line[0].x, plot.height),
                                               line[0]]) : []
    }

    Item {
        id: plot
        objectName: "plot"
        x: display.gutter
        width: parent.width - x
        height: parent.height - display.foot
        clip: true

        readonly property real slot: width / (display.samples - 1)
        function yOf(share) { return height * (1 - share) }
        onWidthChanged: display.draw()
        onHeightChanged: display.draw()

        Repeater {
            model: marks.model
            Rectangle {
                required property int modelData
                y: Math.round(plot.yOf(Displays.share(modelData, display.floorDb)))
                width: plot.width
                height: KanteStyle.borderWidth
                color: KanteStyle.ruleColor
            }
        }
        Shape {
            x: plot.slot * (1 - display.phase)
            width: plot.width
            height: plot.height
            preferredRendererType: Shape.CurveRenderer

            ShapePath {
                strokeColor: "transparent"
                strokeWidth: -1
                fillColor: KanteStyle.tint(KanteStyle.accentColor, KanteStyle.strongFillLevel)
                PathPolyline { id: area }
            }
            ShapePath {
                strokeColor: KanteStyle.accentColor
                strokeWidth: KanteStyle.lineWidth
                fillColor: "transparent"
                PathPolyline { id: stroke }
            }
        }

        HoverHandler { id: hover }
        KanteHoverTip {
            // The sample under the pointer.
            readonly property int at: display.steps >= 0
                ? display.history.length - 1 - Math.round((plot.width - hover.point.position.x) / plot.slot) : -1
            text: at < 0 || at >= display.history.length ? names.loudness
                : Math.round((display.history[at] - 1) * -display.floorDb) + " dB"
        }
    }

    Repeater {
        id: marks
        model: [-12, -24, -36]
        DisplayMark {
            required property int modelData
            text: modelData
            x: display.gutter - width - KanteStyle.unit(4)
            y: plot.yOf(Displays.share(modelData, display.floorDb)) - height / 2
        }
    }
    DisplayMark {
        text: "dB"
        anchors.bottom: parent.bottom
    }
    DisplayMark {
        text: "-" + display.seconds + " s"
        x: display.gutter
        anchors.bottom: parent.bottom
    }
    DisplayMark {
        text: names.now
        anchors.right: parent.right
        anchors.bottom: parent.bottom
    }
}
