import QtQuick
import Kante
import "displays.js" as Displays
import "visual.js" as Sound

// The spectrum over time: newest at the right, frequency up, the stronger the denser. Each
// column is drawn once; they only move, by fractions of a column.
//
//   seen:      [ older columns ... newest ]<- slides in   -> time
LiveDisplay {
    id: display

    readonly property int columnWidth: 2
    // Milliseconds of a column.
    readonly property int interval: 33
    /** Columns the picture's width holds. */
    readonly property int columns: Math.max(1, Math.floor((width - gutter) / columnWidth))
    // Two more: one slides in, one out.
    readonly property int slots: columns + 2
    /** Columns written since the last clear, and the way to the next one, 0..1. */
    property int total: 0
    property real phase: 0
    /** Columns scrolled so far, fractions too. */
    readonly property real travel: total + phase
    // The column the strip counts from; moved now and then, so no place grows without end.
    property int base: 0
    // What the next column will show.
    property var heard: []

    Accessible.name: names.spectrogram
    DisplayNames { id: names }

    onColumnsChanged: {
        clear()
        if (posed && !live) {
            pose()
        }
    }
    onLost: clear()
    onPose: {
        clear()
        for (var i = 0; i < columns; i++) {
            write(Sound.posedSpectrum(i / 9).map(function (value, bin) {
                return Sound.clamp(value + 0.25 * Math.sin(i / 5 + bin / 3))
            }))
        }
    }

    function clear() {
        total = 0
        base = 0
        phase = 0
        for (var i = 0; i < cells.count; i++) {
            cells.itemAt(i).visible = false
        }
    }

    function quad(values, from) {
        var v = []
        for (var i = from; i < from + 16; i++) {
            v.push(values[i] || 0)
        }
        return Qt.matrix4x4(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7],
                            v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15])
    }

    function write(values) {
        var cell = cells.itemAt(total % slots)
        if (!cell) {
            return
        }
        if (total - base > 20000) {
            var by = total - base - slots
            base += by
            for (var i = 0; i < cells.count; i++) {
                cells.itemAt(i).x -= by * columnWidth
            }
        }
        cell.lows = quad(values, 0)
        cell.highs = quad(values, 16)
        cell.x = (total - base) * columnWidth
        cell.visible = true
        total++
    }

    onStep: function (seconds, sound) {
        if (sound === LiveDisplay.Step.Playing) {
            var now = bins()
            var next = []
            for (var i = 0; i < Displays.BINS; i++) {
                next.push(Sound.follow(heard[i] || 0, now[i] || 0, seconds, 0.02, 0.04))
            }
            heard = next
        }
        phase += seconds * pace * 1000 / interval
        while (phase >= 1) {
            phase -= 1
            write(heard)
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

        // A layer, so it can stand between two pixels.
        Item {
            width: display.slots * display.columnWidth
            height: view.height
            x: view.width - width + (1 - display.phase) * display.columnWidth
            layer.enabled: true
            layer.smooth: true

            Item {
                x: parent.width - (display.total - display.base) * display.columnWidth
                height: parent.height
                Repeater {
                    id: cells
                    model: display.slots
                    ShaderEffect {
                        property matrix4x4 lows
                        property matrix4x4 highs
                        property color ink: KanteStyle.accentTextColor
                        visible: false
                        width: display.columnWidth
                        height: view.height
                        fragmentShader: "qrc:/klang/shaders/spectrogram-column.frag.qsb"
                    }
                }
            }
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
