import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "lookback.js" as Back

// The day as a ring of 24 hours, each as long as it was heard; midnight on top. The hour
// under the pointer, or picked with the arrow keys, is named in the middle and in a tip.
//
//              0
//          18  ●  6
//              12
Item {
    id: ring

    /** 24 × seconds, from hour 0. */
    property var hours: []
    readonly property int favourite: Back.most(hours)
    /** The hour looked at; -1: none. */
    property int picked: -1

    readonly property int named: picked >= 0 ? picked : favourite
    readonly property real radius: Math.min(width, height) / 2 - sizes.labelRoom
    // Grows in once; not where motion is off (the duration is 0 then).
    property real grown: 0

    implicitWidth: KanteStyle.unit(280)
    implicitHeight: KanteStyle.unit(280)
    activeFocusOnTab: true

    Accessible.role: Accessible.Graphic
    Accessible.name: Lang.t("Uhr: gehört je Tageszeit", "Clock: heard by time of day")
    Accessible.description: hours.map(function (secs, h) { return secs > 0 ? ring.said(h) : "" })
        .filter(function (text) { return text !== "" }).join(", ")

    Keys.onLeftPressed: picked = (Math.max(named, 0) + 23) % 24
    Keys.onRightPressed: picked = (named + 1) % 24
    onActiveFocusChanged: {
        if (!activeFocus) {
            picked = -1
        }
    }

    function said(h) {
        return Lang.t(h + " Uhr", h + ":00") + ": " + Back.amount(hours[h] || 0, Lang.t(true, false))
    }

    QtObject {
        id: sizes
        readonly property real labelRoom: KanteStyle.unit(22)
        readonly property real hole: 0.4
        /** Degrees left open between two hours. */
        readonly property real gap: 2
    }

    // An hour and the one read out: two of Kante's data series, apart in any theme.
    readonly property color hourColor: KanteStyle.dataColor(1)
    readonly property color namedColor: KanteStyle.dataColor(0)

    Behavior on grown { NumberAnimation { duration: KanteStyle.durationSlow; easing.type: Easing.OutCubic } }
    Component.onCompleted: grown = 1

    Canvas {
        id: canvas
        anchors.fill: parent
        readonly property var state: [ring.hours, ring.named, ring.grown, ring.radius,
                                      ring.hourColor, ring.namedColor, KanteStyle.tint1Color]
        onStateChanged: requestPaint()
        onPaint: {
            var ctx = getContext("2d")
            ctx.reset()
            var full = ring.radius
            if (full <= 0 || ring.hours.length === 0) {
                return
            }
            var hole = full * sizes.hole
            var fullest = Math.max(1, Math.max.apply(null, ring.hours))
            function wedge(h, outer, color) {
                var from = (h * 15 - 90 + sizes.gap / 2) * Math.PI / 180
                var to = ((h + 1) * 15 - 90 - sizes.gap / 2) * Math.PI / 180
                ctx.fillStyle = color
                ctx.beginPath()
                ctx.arc(width / 2, height / 2, outer, from, to, false)
                ctx.arc(width / 2, height / 2, hole, to, from, true)
                ctx.closePath()
                ctx.fill()
            }
            for (var h = 0; h < 24; h++) {
                wedge(h, full, KanteStyle.tint1Color)
                var share = ring.hours[h] / fullest * ring.grown
                if (share > 0) {
                    wedge(h, hole + Math.max(2, share * (full - hole)), h === ring.named ? ring.namedColor : ring.hourColor)
                }
            }
        }
    }
    Repeater {
        model: [0, 6, 12, 18]
        QQC2.Label {
            textFormat: Text.PlainText
            required property int modelData
            readonly property real angle: (modelData * 15 - 90) * Math.PI / 180
            x: ring.width / 2 + Math.cos(angle) * (ring.radius + sizes.labelRoom / 2) - width / 2
            y: ring.height / 2 + Math.sin(angle) * (ring.radius + sizes.labelRoom / 2) - height / 2
            text: modelData
            font: KanteStyle.monoFont(KanteStyle.labelFont().pointSize, false)
            color: KanteStyle.mutedTextColor
            Accessible.ignored: true
        }
    }
    QQC2.Label {
        textFormat: Text.PlainText
        anchors.centerIn: parent
        width: ring.radius * sizes.hole * 1.8
        visible: ring.named >= 0
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: ring.named >= 0 ? Lang.t(ring.named + " Uhr", ring.named + ":00") + "\n" + Back.amount(ring.hours[ring.named] || 0, Lang.t(true, false)) : ""
        font: KanteStyle.smallFont
        Accessible.ignored: true
    }
    HoverHandler {
        id: hover
        onPointChanged: {
            var x = point.position.x - ring.width / 2
            var y = point.position.y - ring.height / 2
            var near = Math.hypot(x, y) <= ring.radius + sizes.labelRoom
            ring.picked = hovered && near ? Math.floor((Math.atan2(y, x) * 180 / Math.PI + 450) % 360 / 15) : -1
        }
        onHoveredChanged: {
            if (!hovered) {
                ring.picked = -1
            }
        }
    }
    QQC2.ToolTip.visible: (hover.hovered || activeFocus) && picked >= 0
    QQC2.ToolTip.text: KanteStyle.tipText(picked >= 0 ? said(picked) : "")
}
