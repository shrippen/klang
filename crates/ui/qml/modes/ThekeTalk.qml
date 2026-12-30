import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Kante
import ".."

// The talk: what was said, her line, the answers and the field. Too high for its place, it
// scrolls.
Item {
    id: talk

    /** The Theke page. */
    required property var host
    /** The ThekeSearch the field types into. */
    required property var search
    readonly property int gap: KanteStyle.unit(host.narrow ? 6 : 10)
    readonly property bool typing: field.activeFocus
    // The same night as at the counter.
    readonly property color wall: "#170e0d"
    readonly property color ink: KanteStyle.stageTextColor
    readonly property color faded: Qt.alpha(ink, 0.66)
    readonly property color lamp: KanteStyle.stageLabelColor("yellow")
    readonly property color neon: KanteStyle.stageLabelColor("cyan")

    function type(text) {
        field.forceActiveFocus()
        field.text = text
    }
    function clear() { field.text = "" }

    // The focus moves along with the choice if it is on an answer.
    function carryFocus() {
        var next = list.itemAt(host.selected)
        for (var i = 0; next && i < list.count; i++) {
            if (list.itemAt(i).activeFocus) {
                next.forceActiveFocus(Qt.TabFocusReason)
                return
            }
        }
    }

    // Scrolls, no more than needed, until the chosen answer is in sight.
    function reveal() {
        var one = list.itemAt(host.selected)
        if (!one) {
            return
        }
        var top = one.mapToItem(column, 0, 0).y
        var lowest = Math.max(0, column.implicitHeight - flick.height)
        var at = Math.max(Math.min(flick.contentY, top), top + one.height - flick.height)
        flick.contentY = Math.max(0, Math.min(at, lowest))
    }

    Connections {
        target: talk.host
        function onSelectedChanged() {
            talk.carryFocus()
            Qt.callLater(talk.reveal)
        }
        // A new line is read from its start.
        function onLineChanged() {
            flick.contentY = 0
            Qt.callLater(talk.reveal)
        }
    }

    Rectangle {
        anchors.fill: parent
        color: talk.wall

        // Where the counter and the talk meet.
        Rectangle {
            width: talk.host.narrow ? parent.width : KanteStyle.unit(2)
            height: talk.host.narrow ? KanteStyle.unit(2) : parent.height
            color: talk.neon
            opacity: 0.45
        }
    }

    // The talk scrolls above the field, which stays in sight; both stand together.
    Flickable {
        id: flick

        readonly property real edge: talk.host.margin
        readonly property real first: talk.host.narrow ? talk.gap : edge
        readonly property real room: talk.height - first - edge - talk.gap - field.implicitHeight

        x: edge
        // Wide, the talk stands at the height of her face and hands; narrow, right below her.
        y: talk.host.narrow ? first : first + Math.max(0, (room - height) / 2)
        width: talk.width - 2 * edge
        height: Math.max(0, Math.min(room, column.implicitHeight))
        onHeightChanged: Qt.callLater(talk.reveal)
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        // It reveals the chosen answer itself, and the arrows choose.
        Wheel {
            target: flick
            keys: false
            follows: false
        }

        ColumnLayout {
            id: column
            width: flick.width
            onImplicitHeightChanged: Qt.callLater(talk.reveal)
            spacing: talk.gap

            Text {
                objectName: "said"
                Layout.fillWidth: true
                visible: talk.host.said !== ""
                text: talk.host.t("Du: ", "You: ") + talk.host.said
                textFormat: Text.PlainText
                color: talk.faded
                font: KanteStyle.defaultFont
                elide: Text.ElideRight
            }
            Text {
                textFormat: Text.PlainText
                text: "RUNA"
                color: talk.neon
                font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, true)
            }
            Text {
                id: words
                objectName: "line"
                Layout.fillWidth: true
                Layout.minimumHeight: talk.host.narrow ? KanteStyle.unit(48) : KanteStyle.unit(80)
                text: talk.host.line
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: talk.ink
                font.family: KanteStyle.defaultFont.family
                font.pointSize: KanteStyle.defaultFont.pointSize * (talk.host.narrow ? 1.3 : 1.7)
                Accessible.name: text

                // Each new line comes up quickly and is read out.
                onTextChanged: {
                    if (KanteStyle.animate) {
                        arrive.restart()
                    }
                    if (words.Accessible.announce) {
                        words.Accessible.announce(words.text)
                    }
                }
                NumberAnimation { id: arrive; target: words; property: "opacity"; from: 0; to: 1; duration: KanteStyle.duration }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: KanteStyle.unit(4)

                Repeater {
                    id: list
                    model: talk.host.answers
                    delegate: ThekeAnswer {
                        required property var modelData
                        required property int index
                        objectName: "answer" + index
                        Layout.fillWidth: true
                        number: index + 1
                        text: modelData.text
                        chosen: talk.host.selected === index
                        small: talk.host.narrow
                        ink: talk.ink
                        lamp: talk.lamp
                        // Placed, or chosen, after a change of the answers.
                        onYChanged: Qt.callLater(talk.reveal)
                        onClicked: talk.host.take(index)
                        onActiveFocusChanged: {
                            if (activeFocus) {
                                talk.host.selected = index
                            }
                        }
                    }
                }
            }
        }
    }
    T.TextField {
        id: field
        objectName: "field"
        x: flick.x
        y: flick.y + flick.height + talk.gap
        width: flick.width
        implicitHeight: KanteStyle.unit(talk.host.narrow ? 34 : 40)
        leftPadding: KanteStyle.unit(12)
        rightPadding: KanteStyle.unit(12)
        verticalAlignment: TextInput.AlignVCenter
        color: talk.ink
        selectionColor: talk.neon
        selectedTextColor: talk.wall
        font: KanteStyle.defaultFont
        placeholderText: talk.host.t("Oder sag es selbst …", "Or say it yourself …")
        Accessible.name: placeholderText
        background: Rectangle {
            color: Qt.alpha(talk.ink, 0.07)

            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: KanteStyle.unit(2)
                color: field.activeFocus ? talk.neon : Qt.alpha(talk.ink, 0.3)
            }
        }
        // The template draws no placeholder of its own.
        Text {
            textFormat: Text.PlainText
            anchors { fill: parent; leftMargin: field.leftPadding; rightMargin: field.rightPadding }
            visible: field.text === ""
            verticalAlignment: Text.AlignVCenter
            text: field.placeholderText
            elide: Text.ElideRight
            color: talk.faded
            font: field.font
        }
        onTextEdited: talk.search.type(field.text)
        Keys.onPressed: function (event) {
            var host = talk.host
            switch (event.key) {
            case Qt.Key_Escape: host.leaveField(); break
            case Qt.Key_Return:
            case Qt.Key_Enter: talk.search.submit(); break
            case Qt.Key_Up: host.choose(-1); break
            case Qt.Key_Down: host.choose(1); break
            default: return
            }
            event.accepted = true
        }
    }
}
