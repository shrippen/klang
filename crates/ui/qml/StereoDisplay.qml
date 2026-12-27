import QtQuick
import QtQuick.Shapes
import Kante
import "scope.js" as Scope
import "lang.js" as Lang

// The stereo field: left against right, turned so that mono stands upright, with an afterglow;
// below it how alike the two are.
//
//       L    M    R
//         ╲  │  ╱
//      S ───(∙∙)─── S
//   -1 ├─────┼──▮──┤ +1
SampleDisplay {
    id: display

    // Pictures that glow on: the newest and those before it, each dimmer.
    readonly property int layers: 4
    readonly property real fade: 0.45
    // Every second frame is enough for the line.
    readonly property int thin: 2
    /** The picture now written last, of `layers`. */
    property int head: 0
    /** How bright it all still is, on the way to rest. */
    property real held: 1
    /** +1 mono, -1 against each other, 0 silent. */
    property real correlation: 0
    /** Seconds the light takes to die, and the marker to follow. */
    readonly property real sink: 0.2
    readonly property real calm: 0.1
    property real wanted: 0
    readonly property real strip: KanteStyle.unit(20)

    Accessible.name: names.stereo
    DisplayNames { id: names }

    function path(points) {
        return points.map(function (p) {
            return Qt.point(plot.width / 2 + p.x * plot.reach, plot.height / 2 - p.y * plot.reach)
        })
    }
    function show(report) {
        var samples = Scope.newest(report)
        held = 1
        head = (head + 1) % layers
        traces.itemAt(head).points = Scope.field(samples, thin)
        wanted = Scope.correlation(samples)
    }
    function clear() {
        for (var i = 0; i < layers; i++) {
            traces.itemAt(i).points = []
        }
        wanted = 0
        correlation = 0
    }

    onStep: function (seconds, sound) {
        if (sound === LiveDisplay.Step.Resting) {
            held *= Math.exp(-seconds / sink)
            wanted = 0
        } else {
            var samples = fresh()
            if (samples) {
                show(samples)
            }
        }
        correlation += (wanted - correlation) * (1 - Math.exp(-seconds / calm))
    }
    onRest: clear()
    onPose: {
        show(Scope.posed())
        correlation = wanted
    }

    Item {
        id: plot
        objectName: "plot"
        width: parent.width
        height: parent.height - display.strip
        // Full scale in mono reaches from the middle this far; the letters stand beyond.
        readonly property real reach: Math.max(0, Math.min(width, height) / 2 - KanteStyle.unit(14))
        clip: true

        component Axis: Rectangle {
            property real angle: 0
            anchors.centerIn: parent
            width: KanteStyle.borderWidth
            height: 2 * plot.reach
            rotation: angle
            antialiasing: true
            color: KanteStyle.ruleColor
        }
        Axis {}
        Axis { angle: 90 }
        // The channels alone lie on the diagonals.
        Axis { angle: 45; height: Math.SQRT2 * plot.reach }
        Axis { angle: -45; height: Math.SQRT2 * plot.reach }

        Repeater {
            id: traces
            model: display.layers
            Shape {
                id: glow
                required property int index
                property var points: []
                readonly property int age: (display.head - index + display.layers) % display.layers
                anchors.fill: parent
                opacity: Math.pow(display.fade, age) * display.held
                ShapePath {
                    strokeColor: KanteStyle.accentColor
                    // In mono it lies on the M axis: wider than that.
                    strokeWidth: KanteStyle.lineWidth
                    fillColor: "transparent"
                    PathPolyline { path: display.path(glow.points) }
                }
            }
        }

        component Mark: DisplayMark {
            property real atX: 0
            property real atY: 0
            x: plot.width / 2 + atX * plot.reach - width / 2
            y: plot.height / 2 - atY * plot.reach - height / 2
        }
        readonly property real beyond: reach > 0 ? KanteStyle.unit(7) / reach : 0
        Mark { text: "M"; atY: 1 + plot.beyond }
        Mark { text: "L"; atX: -0.5 - plot.beyond; atY: 0.5 + plot.beyond }
        Mark { text: "R"; atX: 0.5 + plot.beyond; atY: 0.5 + plot.beyond }
        Mark { text: "S"; atX: -1 - plot.beyond }
        Mark { text: "S"; atX: 1 + plot.beyond }

        HoverHandler { id: hover }
        KanteHoverTip {
            text: Lang.t("Links gegen rechts · Korrelation %1", "Left against right · correlation %1")
                .arg(Scope.signed(display.correlation))
        }
    }

    Item {
        id: meter
        objectName: "correlationMeter"
        y: plot.height
        width: parent.width
        height: display.strip
        readonly property real inset: KanteStyle.unit(20)
        function xOf(value) { return inset + (value + 1) / 2 * (width - 2 * inset) }

        Rectangle {
            x: meter.xOf(-1)
            width: meter.xOf(1) - x
            height: KanteStyle.borderWidth
            y: KanteStyle.unit(5)
            color: KanteStyle.ruleColor
        }
        Repeater {
            model: [-1, 0, 1]
            Item {
                required property int modelData
                x: meter.xOf(modelData)
                Rectangle {
                    x: -width / 2
                    y: KanteStyle.unit(2)
                    width: KanteStyle.borderWidth
                    height: KanteStyle.unit(7)
                    color: KanteStyle.mutedTextColor
                }
                DisplayMark {
                    text: (parent.modelData > 0 ? "+" : "") + parent.modelData
                    x: -width / 2
                    y: KanteStyle.unit(9)
                }
            }
        }
        Rectangle {
            objectName: "correlationMarker"
            width: KanteStyle.unit(4)
            height: KanteStyle.unit(9)
            x: meter.xOf(display.correlation) - width / 2
            y: KanteStyle.unit(1)
            color: display.correlation < 0 ? KanteStyle.negativeTextColor : KanteStyle.accentColor
        }
        HoverHandler { id: meterHover }
        KanteHoverTip {
            text: Lang.t("Korrelation %1: +1 mono, -1 gegenphasig", "Correlation %1: +1 mono, -1 out of phase")
                .arg(Scope.signed(display.correlation))
        }
    }
}
