import QtQuick
import QtQuick.Controls as QQC2
import Kante

// Echolot's time axis: oldest year left, the year you listen in marked; seen songs sit on
// their year; a ping's reach in years widens as the ring grows. `host` is the Echolot page.
Item {
    id: axis
    required property var host
    implicitHeight: host.axisH
    Accessible.role: Accessible.Slider
    Accessible.name: host.t("Jahr, in dem du hörst", "Year you listen in")

    readonly property real lineY: height - KanteStyle.unit(24)
    readonly property real room: Math.max(1, width - host.axisPad * 2)
    readonly property int tickEvery: Math.max(1, Math.ceil(host.tickGapPx / (room / Math.max(1, host.span))))

    function xOf(year) {
        return host.axisPad + (host.span > 0 ? (year - host.oldest) / host.span * room : room / 2)
    }

    function setFrom(x) {
        if (host.span > 0) {
            host.go(host.oldest + (x - host.axisPad) / room * host.span)
        }
    }

    Rectangle {
        x: host.axisPad
        y: axis.lineY
        width: axis.room
        height: KanteStyle.lineWidth
        color: KanteStyle.mutedTextColor
    }
    Repeater {
        model: host.span / axis.tickEvery + 1
        delegate: Item {
            required property int index
            readonly property int year: host.oldest + index * axis.tickEvery
            visible: year <= host.newest
            x: axis.xOf(year)
            Rectangle {
                x: -width / 2
                y: axis.lineY
                width: KanteStyle.lineWidth
                height: KanteStyle.unit(6)
                color: KanteStyle.mutedTextColor
            }
            QQC2.Label {
                textFormat: Text.PlainText
                x: -width / 2
                y: axis.lineY + KanteStyle.unit(6)
                text: parent.year
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
            }
        }
    }

    // How far the pings have reached in years either side of where they were sent.
    Repeater {
        model: host.pings
        delegate: Rectangle {
            required property var modelData
            readonly property real years: Math.max(0, (host.clock - modelData.t0) * host.pingMps) / host.yearM
            readonly property real from: Math.max(axis.xOf(host.oldest), axis.xOf(modelData.year - years))
            readonly property real to: Math.min(axis.xOf(host.newest), axis.xOf(modelData.year + years))
            x: from
            y: axis.lineY - KanteStyle.unit(2)
            width: Math.max(0, to - from)
            height: KanteStyle.unit(4)
            color: KanteStyle.focusColor
            opacity: Math.max(0, 1 - years * host.yearM / host.rangeM)
        }
    }

    Repeater {
        model: host.songs
        delegate: Rectangle {
            required property var modelData
            readonly property real shown: { host.clock; return host.shownOf(modelData) }
            visible: shown > 0.01
            opacity: shown
            x: axis.xOf(modelData.year) - width / 2
            y: axis.lineY - height - KanteStyle.unit(4)
            width: KanteStyle.unit(8)
            height: width
            radius: width / 2
            color: KanteStyle.focusColor
            KanteHoverTip { text: host.describeSong(modelData) }
        }
    }

    // You, in this year.
    Rectangle {
        x: axis.xOf(host.at) - width / 2
        y: axis.lineY - height / 2
        width: KanteStyle.unit(14)
        height: width
        rotation: 45
        color: KanteStyle.strongTextColor
    }
    QQC2.Label {
        textFormat: Text.PlainText
        x: Math.max(0, Math.min(axis.width - width, axis.xOf(host.at) - width / 2))
        y: 0
        text: host.t("Du hörst in ", "You listen in ") + host.at
        color: KanteStyle.strongTextColor
        font.bold: true
    }

    MouseArea {
        anchors.fill: parent
        enabled: host.span > 0
        cursorShape: Qt.PointingHandCursor
        onPressed: function (m) { axis.setFrom(m.x) }
        onPositionChanged: function (m) {
            if (pressed) {
                axis.setFrom(m.x)
            }
        }
    }
}
