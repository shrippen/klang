import QtQuick
import QtQuick.Controls as QQC2
import Kante
import ".."
import "linie.js" as Line

// The line to scale, from left to right; it scrolls when the stops need more room, following
// the train.
//
//   ─□─□─[train▶]──□────□──────□───□═╡ terminus ┄┄┄ (goes on by ear)
//     \ \          \    \      \   \
//      02:51 Title  ...labels at an angle
Item {
    id: map

    /** The Linie page. */
    required property var host

    readonly property real lineY: KanteStyle.unit(78)
    readonly property real angle: 26
    readonly property real labelMax: Math.min(KanteStyle.unit(220),
        (height - lineY - KanteStyle.unit(28)) / Math.sin(angle * Math.PI / 180))
    readonly property real trainX: host.leadIn + Line.xOf(host.plan, host.position)
    readonly property real endX: host.leadIn + host.plan.end
    // The person scrolled: the map stays there for a while.
    property bool looking: false

    // Keeps `x` in the left part of the view.
    function follow() {
        if (looking || flick.dragging || buffer.dragging) {
            return
        }
        var at = trainX - flick.contentX
        if (at > flick.width * 0.45 || at < flick.width * 0.1) {
            reveal(trainX - flick.width * 0.22)
        }
    }
    function reveal(left) {
        flick.contentX = Math.max(0, Math.min(flick.contentWidth - flick.width, left))
    }

    onTrainXChanged: follow()
    onWidthChanged: follow()

    Connections {
        target: map.host
        // It stands behind the terminus.
        function onNoteChanged() {
            if (map.host.note !== "") {
                map.look()
                map.reveal(flick.contentWidth - flick.width)
            }
        }
        function onSelectedChanged() {
            var at = map.host.stops.findIndex(function (s) { return s.key === map.host.selected })
            if (!map.host.keyed || at < 0) {
                return
            }
            var x = map.host.leadIn + map.host.plan.xs[at]
            if (x < flick.contentX || x > flick.contentX + flick.width - map.host.leadIn) {
                map.reveal(x - flick.width / 3)
            }
        }
    }
    Timer {
        id: looked
        interval: 8000
        onTriggered: {
            map.looking = false
            map.follow()
        }
    }
    function look() {
        looking = true
        looked.restart()
    }

    Flickable {
        id: flick
        anchors.fill: parent
        contentWidth: Math.max(width, map.endX + map.host.tail)
        contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        clip: true
        onMovementStarted: map.look()

        // The keys are the line's.
        Wheel {
            target: flick
            keys: false
        }
        // The stops are chosen, not focused (`onSelectedChanged`).
        SideWheel {
            view: flick
            follows: false
            onTurned: map.look()
        }

        Item {
            id: content
            width: flick.contentWidth
            height: flick.height

            // The line: up to the terminus, dashed behind it.
            Rectangle {
                x: 0
                y: map.lineY - height / 2
                width: map.endX
                height: KanteStyle.unit(6)
                color: map.host.lineColor
            }
            Repeater {
                model: Math.ceil(Math.max(0, content.width - map.endX) / KanteStyle.unit(16))
                delegate: Rectangle {
                    required property int index
                    x: map.endX + index * KanteStyle.unit(16) + KanteStyle.unit(8)
                    y: map.lineY - height / 2
                    width: KanteStyle.unit(8)
                    height: KanteStyle.unit(3)
                    color: KanteStyle.mutedTextColor
                }
            }
            QQC2.Label {
                textFormat: Text.PlainText
                x: map.endX + KanteStyle.unit(20)
                y: map.lineY + KanteStyle.unit(12)
                width: map.host.tail - KanteStyle.unit(40)
                wrapMode: Text.WordWrap
                color: KanteStyle.mutedTextColor
                font: KanteStyle.smallFont
                objectName: "beyond"
                text: map.host.note !== "" ? map.host.note : map.host.afterwards
            }

            Repeater {
                model: map.host.narrow ? 0 : map.host.stops.length
                delegate: Stop {}
            }

            Train {
                visible: map.host.current >= 0
                x: map.trainX - width / 2
                y: map.lineY - height - KanteStyle.unit(8)
            }

            Buffer { id: buffer }
        }
    }

    // A song's beginning: a square on the line, its time and title slanting below.
    component Stop: Item {
        id: stop
        required property int index
        readonly property var halt: map.host.stops[index] || ({})
        readonly property real at: map.host.plan.xs[index] || 0
        readonly property bool off: grip.dragging && Math.abs(grip.offset.y) > map.host.offLine
        readonly property bool gone: map.host.taken.indexOf(halt.key) >= 0
        readonly property color tone: off || halt.broken ? KanteStyle.negativeTextColor : map.host.lineColor
        readonly property real square: KanteStyle.unit(16)

        objectName: "stop" + halt.key
        x: map.host.leadIn + at + grip.offset.x
        y: map.lineY + grip.offset.y
        z: grip.dragging ? 2 : 0
        opacity: gone ? 0.3 : halt.state === Line.State.Passed ? 0.45 : 1

        Rectangle {
            visible: stop.halt.next === true
            anchors.centerIn: mark
            width: stop.square + KanteStyle.unit(9)
            height: width
            color: "transparent"
            border.width: KanteStyle.unit(2)
            border.color: stop.tone
        }
        Rectangle {
            id: mark
            x: -width / 2
            y: -height / 2
            width: stop.square
            height: width
            color: stop.halt.state === Line.State.Now ? stop.tone : KanteStyle.backgroundColor
            border.width: KanteStyle.unit(3)
            border.color: stop.tone
        }
        Rectangle {
            visible: map.host.keyed && map.host.selected === stop.halt.key
            anchors.centerIn: mark
            width: stop.square + KanteStyle.unit(16)
            height: width
            radius: width / 2
            color: "transparent"
            border.width: KanteStyle.unit(2)
            border.color: KanteStyle.focusColor
        }

        QQC2.Label {
            objectName: "label" + stop.halt.key
            y: stop.square
            width: Math.min(implicitWidth, map.labelMax)
            transformOrigin: Item.TopLeft
            rotation: map.angle
            // Native text frays when slanted.
            renderType: Text.QtRendering
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: stop.off ? map.host.t("raus aus der Fahrt", "off the line")
                : map.host.clockAt(stop.halt.start || 0) + " " + (stop.halt.title || "")
            color: stop.off ? KanteStyle.negativeTextColor
                : stop.halt.state === Line.State.Now ? KanteStyle.strongTextColor : KanteStyle.textColor
            font.strikeout: stop.halt.broken === true

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: map.host.jump(stop.halt.key)
            }
        }

        LinieGrip {
            id: grip
            objectName: "grip" + stop.halt.key
            x: -width / 2
            y: -height / 2
            width: KanteStyle.unit(34)
            height: width
            space: content
            draggable: stop.halt.state !== Line.State.Now
            onTapped: map.host.jump(stop.halt.key)
            onDropped: function (way) { map.host.drop(stop.halt.key, stop.at + way.x, Math.abs(way.y)) }
            Accessible.role: Accessible.Button
            Accessible.name: stop.halt.key !== undefined ? map.host.stopName(stop.halt) : ""
            Accessible.onPressAction: map.host.jump(stop.halt.key)
        }
        KanteHoverTip {
            target: grip
            text: stop.halt.title + "\n" + stop.halt.artist
        }
    }

    // The train: a light carriage with its windows and wheels, its nose and lamp to the right.
    component Train: Item {
        width: KanteStyle.unit(62)
        height: KanteStyle.unit(28)

        KantePolygon {
            width: parent.width
            height: KanteStyle.unit(22)
            fillColor: KanteStyle.strongTextColor
            cutTopRight: KanteStyle.unit(14)
        }
        Row {
            x: KanteStyle.unit(6)
            y: KanteStyle.unit(5)
            spacing: KanteStyle.unit(4)
            Repeater {
                model: 4
                delegate: Rectangle {
                    width: KanteStyle.unit(8)
                    height: KanteStyle.unit(8)
                    color: map.host.lineColor
                }
            }
        }
        Rectangle {
            x: parent.width - width
            y: KanteStyle.unit(15)
            width: KanteStyle.unit(4)
            height: width
            color: map.host.lineColor
        }
        Repeater {
            model: [8, 18, 38, 48]
            delegate: Rectangle {
                required property int modelData
                x: KanteStyle.unit(modelData)
                y: KanteStyle.unit(21)
                width: KanteStyle.unit(7)
                height: width
                radius: width / 2
                color: KanteStyle.strongTextColor
            }
        }
    }

    // The buffer stop at the end of the line; dragged, the line gets shorter or longer.
    component Buffer: Item {
        id: end
        readonly property alias dragging: hold.dragging
        readonly property real moved: Math.max(map.trainX, map.endX + hold.offset.x)
        readonly property real shownT: map.host.dragT === null ? map.host.endT : map.host.dragT

        x: moved
        y: map.lineY
        z: 1

        Rectangle {
            x: -width / 2
            y: -height / 2
            width: KanteStyle.unit(8)
            height: KanteStyle.unit(34)
            color: map.host.lineColor
        }
        Repeater {
            model: [-1, 1]
            delegate: Rectangle {
                required property int modelData
                x: -KanteStyle.unit(10)
                y: modelData * KanteStyle.unit(11) - height / 2
                width: KanteStyle.unit(8)
                height: KanteStyle.unit(6)
                color: KanteStyle.strongTextColor
            }
        }
        QQC2.Label {
            textFormat: Text.PlainText
            x: -width / 2
            y: -KanteStyle.unit(66)
            horizontalAlignment: Text.AlignHCenter
            text: map.host.t("Endstation\nan ", "Terminus\nat ") + map.host.clockAt(end.shownT)
            color: hold.dragging || hold.activeFocus ? map.host.lineColor : KanteStyle.strongTextColor
            font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, true)
        }
        Rectangle {
            visible: hold.activeFocus
            anchors.centerIn: hold
            width: hold.width
            height: hold.height
            color: "transparent"
            border.width: KanteStyle.unit(2)
            border.color: KanteStyle.focusColor
        }

        LinieGrip {
            id: hold
            objectName: "terminus"
            x: -width / 2
            y: -height / 2
            width: KanteStyle.unit(34)
            height: KanteStyle.unit(44)
            space: content
            cursorShape: Qt.SizeHorCursor
            onTapped: forceActiveFocus()
            activeFocusOnTab: true
            Accessible.role: Accessible.Slider
            Accessible.name: map.host.t("Endstation, an ", "Terminus, at ") + map.host.clockAt(end.shownT)
            Keys.onLeftPressed: map.host.earlier()
            Keys.onRightPressed: map.host.further()
            onOffsetChanged: {
                if (!dragging) {
                    return
                }
                map.host.dragT = Line.timeOf(map.host.plan, end.moved - map.host.leadIn)
                if (end.moved - flick.contentX > flick.width - KanteStyle.unit(40)) {
                    map.reveal(end.moved - flick.width + KanteStyle.unit(40))
                }
            }
            onDropped: {
                var t = map.host.dragT
                map.host.dragT = null
                if (t !== null) {
                    map.host.endAt(t)
                }
            }
            onCanceled: map.host.dragT = null
        }
        KanteHoverTip {
            target: hold
            text: map.host.t("Ziehen: früher enden oder weiter fahren. An ", "Drag: end earlier or go further. At ")
                + map.host.clockAt(end.shownT)
        }
    }
}
