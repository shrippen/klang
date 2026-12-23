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

    Flickable {
        id: flick
        anchors { fill: parent; margins: talk.host.margin; topMargin: talk.host.narrow ? talk.gap : talk.host.margin }
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: column
            width: flick.width
            // Wide, the talk stands at the height of her face and hands; narrow, right below her.
            y: talk.host.narrow ? 0 : Math.max(0, (flick.height - implicitHeight) / 2)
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
                        onClicked: talk.host.take(index)
                        onActiveFocusChanged: {
                            if (activeFocus) {
                                talk.host.selected = index
                            }
                        }
                    }
                }
            }
            T.TextField {
                id: field
                objectName: "field"
                Layout.fillWidth: true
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
                    anchors { fill: parent; leftMargin: field.leftPadding; rightMargin: field.rightPadding }
                    visible: field.text === ""
                    verticalAlignment: Text.AlignVCenter
                    text: field.placeholderText
                    elide: Text.ElideRight
                    color: talk.faded
                    font: field.font
                }
                onTextEdited: talk.host.search(field.text)
                Keys.onPressed: function (event) {
                    var host = talk.host
                    switch (event.key) {
                    case Qt.Key_Escape: host.leaveField(); break
                    case Qt.Key_Return:
                    case Qt.Key_Enter: host.submit(); break
                    case Qt.Key_Up: host.choose(-1); break
                    case Qt.Key_Down: host.choose(1); break
                    default: return
                    }
                    event.accepted = true
                }
            }
        }
    }
}
