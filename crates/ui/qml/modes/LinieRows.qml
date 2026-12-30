import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import ".."
import "linie.js" as Line

// The line upright, for a narrow window: a row per stop (time, stop, title), the terminus
// held below them.
//
//   02:51  □ Title
//          ▣ (train)
//   02:58  □ Title
//   ═╡ Endstation 03:14      [früher enden] [weiter fahren]
ColumnLayout {
    id: rows

    /** The Linie page. */
    required property var host

    readonly property real lineX: host.margin + KanteStyle.unit(58)
    readonly property int currentAt: host.stops.findIndex(function (s) { return s.key === rows.host.current })

    spacing: 0

    // The song playing near the top.
    function follow() {
        if (flick.dragging) {
            return
        }
        var top = (currentAt - 1) * host.rowHeight
        flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, top))
    }
    onCurrentAtChanged: follow()
    onHeightChanged: follow()

    Flickable {
        id: flick
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentHeight: content.height
        contentWidth: width
        clip: true
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        // The keys are the line's.
        Wheel {
            target: flick
            keys: false
        }

        Item {
            id: content
            width: flick.width
            height: rows.host.plan.end

            Rectangle {
                x: rows.lineX - width / 2
                width: KanteStyle.unit(6)
                height: parent.height
                color: rows.host.lineColor
            }
            Repeater {
                model: rows.host.narrow ? rows.host.stops.length : 0
                delegate: Stop {}
            }
            // The train, between the song playing and the next as far as it has come.
            KantePolygon {
                visible: rows.currentAt >= 0
                x: rows.lineX - width / 2
                y: rows.host.rowHeight / 2 - height / 2 + rows.currentAt * rows.host.rowHeight
                    + rows.host.rowHeight * Math.min(1, rows.host.position / Math.max(1, rows.host.songLength))
                width: KanteStyle.unit(20)
                height: KanteStyle.unit(30)
                fillColor: KanteStyle.strongTextColor
                cutTopRight: KanteStyle.unit(8)

                Column {
                    anchors.centerIn: parent
                    spacing: KanteStyle.unit(4)
                    Repeater {
                        model: 2
                        delegate: Rectangle {
                            width: KanteStyle.unit(10)
                            height: KanteStyle.unit(8)
                            color: rows.host.lineColor
                        }
                    }
                }
            }
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.preferredHeight: rows.host.rowHeight
        z: 1

        Rectangle {
            x: rows.lineX - width / 2
            y: parent.height / 2 - height / 2 + hold.offset.y
            width: KanteStyle.unit(34)
            height: KanteStyle.unit(8)
            color: rows.host.lineColor
        }
        QQC2.Label {
            textFormat: Text.PlainText
            x: rows.lineX + KanteStyle.unit(24)
            anchors.verticalCenter: parent.verticalCenter
            text: rows.host.t("Endstation ", "Terminus ")
                + rows.host.clockAt(rows.host.dragT === null ? rows.host.endT : rows.host.dragT)
            color: KanteStyle.strongTextColor
            font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, true)
        }
        LinieGrip {
            id: hold
            objectName: "terminus"
            x: rows.lineX - width / 2
            width: KanteStyle.unit(220)
            height: parent.height
            space: rows
            cursorShape: Qt.SizeVerCursor
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            Accessible.name: rows.host.t("Endstation, an ", "Terminus, at ") + rows.host.clockAt(rows.host.endT)
            Keys.onUpPressed: rows.host.earlier()
            Keys.onDownPressed: rows.host.further()
            onOffsetChanged: {
                if (dragging) {
                    rows.host.dragT = Line.timeOf(rows.host.plan, rows.host.plan.end + offset.y)
                }
            }
            onDropped: {
                var t = rows.host.dragT
                rows.host.dragT = null
                if (t !== null) {
                    rows.host.endAt(t)
                }
            }
            onCanceled: rows.host.dragT = null
        }
    }
    QQC2.Label {
        textFormat: Text.PlainText
        Layout.fillWidth: true
        Layout.leftMargin: rows.host.margin
        Layout.rightMargin: rows.host.margin
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
        font: KanteStyle.smallFont
        text: rows.host.note !== "" ? rows.host.note : "┄ " + rows.host.afterwards
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: rows.host.margin
        Layout.rightMargin: rows.host.margin
        Layout.topMargin: KanteStyle.unit(4)

        KanteButton {
            objectName: "earlier"
            Layout.fillWidth: true
            text: rows.host.t("früher enden", "end earlier")
            enabled: rows.host.ahead.length > 0
            onClicked: rows.host.earlier()
        }
        KanteButton {
            objectName: "further"
            Layout.fillWidth: true
            text: rows.host.t("weiter fahren", "go further")
            onClicked: rows.host.further()
        }
    }

    component Stop: Item {
        id: stop
        required property int index
        readonly property var halt: rows.host.stops[index] || ({})
        readonly property bool off: grip.dragging && Math.abs(grip.offset.x) > rows.host.offLine
        readonly property bool gone: rows.host.taken.indexOf(halt.key) >= 0
        readonly property color tone: off || halt.broken ? KanteStyle.negativeTextColor : rows.host.lineColor

        objectName: "stop" + halt.key
        x: grip.offset.x
        y: index * rows.host.rowHeight + grip.offset.y
        z: grip.dragging ? 2 : 0
        width: content.width
        height: rows.host.rowHeight
        opacity: gone ? 0.3 : halt.state === Line.State.Passed ? 0.45 : 1

        QQC2.Label {
            textFormat: Text.PlainText
            x: rows.host.margin
            anchors.verticalCenter: parent.verticalCenter
            text: rows.host.clockAt(stop.halt.start || 0)
            color: KanteStyle.mutedTextColor
            font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize)
        }
        Rectangle {
            id: mark
            x: rows.lineX - width / 2
            anchors.verticalCenter: parent.verticalCenter
            width: KanteStyle.unit(16)
            height: width
            color: stop.halt.state === Line.State.Now ? stop.tone : KanteStyle.backgroundColor
            border.width: KanteStyle.unit(3)
            border.color: stop.tone
        }
        Rectangle {
            visible: stop.halt.next === true || (rows.host.keyed && rows.host.selected === stop.halt.key)
            anchors.centerIn: mark
            width: mark.width + KanteStyle.unit(9)
            height: width
            color: "transparent"
            border.width: KanteStyle.unit(2)
            border.color: rows.host.keyed && rows.host.selected === stop.halt.key ? KanteStyle.focusColor : stop.tone
        }
        QQC2.Label {
            id: name
            objectName: "label" + stop.halt.key
            x: rows.lineX + KanteStyle.unit(24)
            y: KanteStyle.unit(4)
            width: parent.width - x - rows.host.margin
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: stop.off ? rows.host.t("raus aus der Fahrt", "off the line") : stop.halt.title || ""
            color: stop.off ? KanteStyle.negativeTextColor
                : stop.halt.state === Line.State.Now ? KanteStyle.strongTextColor : KanteStyle.textColor
            font.strikeout: stop.halt.broken === true
        }
        QQC2.Label {
            x: name.x
            y: name.y + name.height
            width: name.width
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: stop.halt.artist || ""
            color: KanteStyle.mutedTextColor
            font: KanteStyle.smallFont
        }
        // The row jumps; only the stop itself is taken hold of, so that the rows scroll.
        MouseArea {
            anchors { fill: parent; leftMargin: name.x }
            onClicked: rows.host.jump(stop.halt.key)
        }
        LinieGrip {
            id: grip
            objectName: "grip" + stop.halt.key
            x: rows.lineX - width / 2
            width: rows.host.rowHeight
            height: parent.height
            space: content
            draggable: stop.halt.state !== Line.State.Now
            onTapped: rows.host.jump(stop.halt.key)
            onDropped: function (way) {
                rows.host.drop(stop.halt.key, stop.index * rows.host.rowHeight + way.y, Math.abs(way.x))
            }
            Accessible.role: Accessible.Button
            Accessible.name: stop.halt.key !== undefined ? rows.host.stopName(stop.halt) : ""
            Accessible.onPressAction: rows.host.jump(stop.halt.key)
        }
    }
}
