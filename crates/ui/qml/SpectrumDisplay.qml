import QtQuick
import Kante
import "displays.js" as Displays

// The spectrum: 32 bars from 30 Hz to 16 kHz, each with a peak that falls. One paint per step.
LiveDisplay {
    id: display

    property var bars: silence()
    property var peaks: silence()

    Accessible.name: names.spectrum
    DisplayNames { id: names }

    function silence() {
        var out = []
        for (var i = 0; i < Displays.BINS; i++) {
            out.push(0)
        }
        return out
    }

    onStep: function (seconds) {
        var heard = app ? JSON.parse(app.spectrum) : []
        bars = silence().map(function (zero, i) { return heard[i] || zero })
        peaks = bars.map(function (value, i) { return Displays.peak(display.peaks[i], value, seconds) })
        plot.requestPaint()
    }
    onRest: {
        bars = silence()
        peaks = silence()
        plot.requestPaint()
    }

    KanteCanvas {
        id: plot
        objectName: "plot"
        x: display.gutter
        width: parent.width - x
        height: parent.height - display.foot
        onPaint: {
            var ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            ctx.fillStyle = KanteStyle.ruleColor
            for (var i = 0; i < marks.model.length; i++) {
                ctx.fillRect(0, Math.round(marks.yOf(marks.model[i])), width, KanteStyle.borderWidth)
            }
            var slot = width / Displays.BINS
            var bar = Math.max(1, slot - 1)
            ctx.fillStyle = KanteStyle.accentColor
            for (var b = 0; b < Displays.BINS; b++) {
                ctx.fillRect(b * slot, height * (1 - display.bars[b]), bar, height * display.bars[b])
            }
            ctx.fillStyle = KanteStyle.textColor
            for (var p = 0; p < Displays.BINS; p++) {
                if (display.peaks[p] > 0) {
                    ctx.fillRect(p * slot, height * (1 - display.peaks[p]), bar, KanteStyle.lineWidth)
                }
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
