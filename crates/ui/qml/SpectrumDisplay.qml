import QtQuick
import Kante
import "displays.js" as Displays
import "visual.js" as Sound

// The spectrum: 32 bars from 30 Hz to 16 kHz, each with a peak that falls. The bars are items
// that only change their height, on springs.
LiveDisplay {
    id: display

    property var bars: silence()
    property var peaks: silence()
    // [value, speed] of each bar, and how fast each peak falls.
    property var springs: still()
    property var falls: silence()

    Accessible.name: names.spectrum
    DisplayNames { id: names }

    QtObject {
        id: sizes
        // Rates of the springs (1/s): up at once, down softer.
        readonly property real up: 28
        readonly property real down: 14
        // A peak's way down at pause: there within the time it takes to come to rest.
        readonly property real rest: 10
    }

    function silence() {
        var out = []
        for (var i = 0; i < Displays.BINS; i++) {
            out.push(0)
        }
        return out
    }
    function still() {
        return silence().map(function () { return [0, 0] })
    }

    // Peak `i` after `seconds`: held where the bar pushes it, else gaining speed downwards.
    function fall(i, value, seconds) {
        falls[i] = value >= peaks[i] ? 0 : Math.min(Displays.PEAK_FALL, falls[i] + Displays.PEAK_PULL * seconds)
        return peaks[i] - falls[i] * seconds
    }
    // At pause: from where it is and as fast as it falls, softly to the foot.
    function land(i, seconds) {
        var peak = [peaks[i], -falls[i]]
        Sound.spring(peak, 0, seconds, sizes.rest)
        falls[i] = -peak[1]
        return peak[0]
    }

    onStep: function (seconds, sound) {
        var heard = sound === LiveDisplay.Step.Playing ? bins() : []
        var next = []
        var held = []
        for (var i = 0; i < Displays.BINS; i++) {
            var target = heard[i] || 0
            var rate = target > springs[i][0] ? sizes.up : sizes.down
            var value = Sound.clamp(Sound.spring(springs[i], target, seconds, rate))
            next.push(value)
            held.push(Math.max(value, sound === LiveDisplay.Step.Playing ? fall(i, value, seconds) : land(i, seconds)))
        }
        bars = next
        peaks = held
    }
    onRest: {
        springs = still()
        falls = silence()
        bars = silence()
        peaks = silence()
    }
    onPose: {
        bars = Sound.posedSpectrum(0)
        peaks = bars.map(function (value) { return Math.min(1, value + 0.08) })
        springs = bars.map(function (value) { return [value, 0] })
    }

    Item {
        id: plot
        objectName: "plot"
        x: display.gutter
        width: parent.width - x
        height: parent.height - display.foot
        readonly property real slot: width / Displays.BINS
        readonly property real bar: Math.max(1, slot - 1)

        Repeater {
            model: marks.model
            Rectangle {
                required property int modelData
                y: Math.round(marks.yOf(modelData))
                width: plot.width
                height: KanteStyle.borderWidth
                color: KanteStyle.ruleColor
            }
        }
        Repeater {
            model: Displays.BINS
            Rectangle {
                required property int index
                x: index * plot.slot
                width: plot.bar
                height: plot.height * display.bars[index]
                y: plot.height - height
                antialiasing: true
                color: KanteStyle.accentColor
            }
        }
        Repeater {
            model: Displays.BINS
            Rectangle {
                required property int index
                visible: display.peaks[index] > 0
                x: index * plot.slot
                width: plot.bar
                height: KanteStyle.lineWidth
                y: plot.height * (1 - display.peaks[index])
                antialiasing: true
                color: KanteStyle.textColor
            }
        }

        HoverHandler { id: hover }
        KanteHoverTip {
            text: Displays.hzText(Displays.binHz(Math.max(0, Math.min(Displays.BINS - 1,
                Math.floor(hover.point.position.x / plot.width * Displays.BINS)))))
        }
    }

    Repeater {
        id: marks
        model: [-20, -40, -60]
        function yOf(db) { return plot.height * (1 - Displays.share(db, Displays.SPECTRUM_FLOOR_DB)) }
        DisplayMark {
            required property int modelData
            text: modelData
            x: display.gutter - width - KanteStyle.unit(4)
            y: marks.yOf(modelData) - height / 2
        }
    }
    DisplayMark {
        text: "dB"
        anchors.bottom: parent.bottom
    }
    Repeater {
        model: [100, 1000, 10000]
        DisplayMark {
            required property int modelData
            text: Displays.hzText(modelData)
            x: Math.min(display.width - width, display.gutter + plot.width * Displays.hzShare(modelData) - width / 2)
            anchors.bottom: parent.bottom
        }
    }
}
