import QtQuick
import Kante
import "displays.js" as Displays

// The level of the last 20 seconds in dB, as an area under a line; newest at the right.
LiveDisplay {
    id: display

    readonly property int floorDb: -48
    readonly property int seconds: 20
    readonly property int samples: seconds * 1000 / interval
    /** Shares of the scale, newest last. */
    property var history: []
    property int steps: 0

    // Twenty seconds on a few hundred pixels need no more.
    interval: 100
    Accessible.name: names.loudness
    DisplayNames { id: names }

    onLost: history = []
    onStep: {
        history.push(Displays.share(Displays.db(app ? app.level : 0), floorDb))
        if (history.length > samples) {
            history.shift()
        }
        steps++
        plot.requestPaint()
    }

    KanteCanvas {
        id: plot
        objectName: "plot"
        x: display.gutter
        width: parent.width - x
        height: parent.height - display.foot

        readonly property real slot: width / (display.samples - 1)
        function xOf(i) { return width - (display.history.length - 1 - i) * slot }
        function yOf(share) { return height * (1 - share) }

        onPaint: {
            var ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            ctx.fillStyle = KanteStyle.ruleColor
            for (var m = 0; m < marks.model.length; m++) {
                ctx.fillRect(0, Math.round(yOf(Displays.share(marks.model[m], display.floorDb))), width, KanteStyle.borderWidth)
            }
            var history = display.history
            if (history.length < 2) {
                return
            }
            ctx.beginPath()
            ctx.moveTo(xOf(0), yOf(history[0]))
            for (var i = 1; i < history.length; i++) {
                ctx.lineTo(xOf(i), yOf(history[i]))
            }
            ctx.strokeStyle = KanteStyle.accentColor
            ctx.lineWidth = KanteStyle.lineWidth
            ctx.stroke()
            ctx.lineTo(width, height)
            ctx.lineTo(xOf(0), height)
            ctx.closePath()
            ctx.fillStyle = KanteStyle.tint(KanteStyle.accentColor, KanteStyle.strongFillLevel)
            ctx.fill()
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
