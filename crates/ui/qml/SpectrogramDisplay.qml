import QtQuick
import Kante
import "displays.js" as Displays

// The spectrum over time: newest at the right, frequency up, the stronger the denser. Each step
// draws one column onto one of two pages that move left; the full one is wiped and comes again.
//
//   seen:      [ back page's rest │ front page ]  -> time
LiveDisplay {
    id: display

    readonly property int columnWidth: 2
    /** Columns a page holds: the picture's width. */
    readonly property int columns: Math.max(1, Math.floor((width - gutter) / columnWidth))
    /** Columns on the front page. */
    property int head: 0
    property int front: 0
    property int steps: 0

    Accessible.name: names.spectrogram
    DisplayNames { id: names }

    onColumnsChanged: clear()
    onLost: clear()

    function clear() {
        head = 0
        first.wipe()
        second.wipe()
    }

    onStep: {
        if (head >= columns) {
            front = 1 - front
            head = 0
            pageAt(front).wipe()
        }
        pageAt(front).add(app ? JSON.parse(app.spectrum) : [])
        head++
        steps++
    }

    function pageAt(index) { return index === 0 ? first : second }

    // Where a page stands: the front one ends at the right edge, the other one before it.
    function pageX(index) {
        return (columns - head - (index === front ? 0 : columns)) * columnWidth
    }

    component Page: Canvas {
        property var data: []
        property int drawn: 0
        property bool wiped: false
        // A change of the style repaints all of it.
        readonly property color ink: KanteStyle.accentTextColor
        width: display.columns * display.columnWidth
        height: view.height

        function wipe() {
            data = []
            wiped = true
            requestPaint()
        }
        function add(values) {
            data.push(values)
            markDirty(Qt.rect(drawn * display.columnWidth, 0, display.columnWidth, height))
        }
        function repaint() {
            wiped = true
            requestPaint()
        }
        onInkChanged: repaint()
        onHeightChanged: repaint()

        onPaint: {
            var ctx = getContext("2d")
            if (wiped) {
                ctx.clearRect(0, 0, width, height)
                wiped = false
                drawn = 0
            }
            var cell = height / Displays.BINS
            ctx.fillStyle = ink
            for (; drawn < data.length; drawn++) {
                for (var bin = 0; bin < Displays.BINS; bin++) {
                    // Squared: the loud stands out from the steady rest.
                    ctx.globalAlpha = Math.pow(data[drawn][bin] || 0, 2)
                    ctx.fillRect(drawn * display.columnWidth, height - (bin + 1) * cell,
                                 display.columnWidth, Math.ceil(cell))
                }
            }
            ctx.globalAlpha = 1
        }
    }

    Rectangle {
        id: view
        objectName: "plot"
        // The last column ends at the right edge.
        x: parent.width - width
        width: display.columns * display.columnWidth
        height: parent.height - display.foot
        color: KanteStyle.sunkenColor
        clip: true

        Page {
            id: first
            x: display.pageX(0)
        }
        Page {
            id: second
            x: display.pageX(1)
        }

        HoverHandler { id: hover }
        KanteHoverTip {
            text: Displays.hzText(Displays.shareHz(Math.max(0, Math.min(1, 1 - hover.point.position.y / view.height))))
        }
    }

    Repeater {
        model: [100, 1000, 10000]
        DisplayMark {
            required property int modelData
            text: modelData < 1000 ? modelData : (modelData / 1000) + "k"
            x: display.gutter - width - KanteStyle.unit(4)
            y: Math.max(0, view.height * (1 - Displays.hzShare(modelData)) - height / 2)
        }
    }
    DisplayMark {
        text: "Hz"
        anchors.bottom: parent.bottom
    }
    DisplayMark {
        text: "-" + Math.round(display.columns * display.interval / 1000) + " s"
        x: view.x
        anchors.bottom: parent.bottom
    }
    // What the density says.
    Row {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        spacing: KanteStyle.unit(4)
        // Small (in the popup) the bare gradient must do.
        readonly property bool worded: display.width >= KanteStyle.unit(240)
        DisplayMark {
            visible: parent.worded
            text: names.quiet
        }
        Rectangle {
            width: KanteStyle.unit(40)
            height: KanteStyle.unit(6)
            anchors.verticalCenter: parent.verticalCenter
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.alpha(KanteStyle.accentTextColor, 0) }
                GradientStop { position: 1; color: KanteStyle.accentTextColor }
            }
        }
        DisplayMark {
            visible: parent.worded
            text: names.loud
        }
    }
}
