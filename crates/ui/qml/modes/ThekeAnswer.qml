import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante

// One thing to say back: its key in a cut corner, the words beside it.
QQC2.AbstractButton {
    id: answer

    property int number: 0
    property bool chosen: false
    property bool small: false
    property color ink
    property color lamp
    // What Return takes, and only that: the pointer just tints, and the focus goes where the
    // choice goes.
    readonly property bool lit: chosen
    // Dark on the lamp's yellow.
    readonly property color dark: "#1a100c"

    implicitHeight: Math.max(KanteStyle.unit(small ? 32 : 40), label.implicitHeight + KanteStyle.unit(10))
    Accessible.name: number + ": " + text
    Accessible.onPressAction: answer.clicked()

    background: KantePolygon {
        fillColor: answer.lit ? answer.lamp : Qt.alpha(answer.ink, answer.hovered ? 0.2 : 0.07)
        cutTopRight: KanteStyle.unit(10)
        cutBottomLeft: KanteStyle.unit(10)
    }
    contentItem: RowLayout {
        spacing: KanteStyle.unit(12)

        Text {
            textFormat: Text.PlainText
            Layout.leftMargin: KanteStyle.unit(14)
            text: answer.number
            color: answer.lit ? answer.dark : answer.lamp
            font: KanteStyle.monoFont(KanteStyle.defaultFont.pointSize, true)
        }
        Text {
            id: label
            Layout.fillWidth: true
            Layout.rightMargin: KanteStyle.unit(10)
            text: answer.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            color: answer.lit ? answer.dark : answer.ink
            font: KanteStyle.defaultFont
        }
    }
}
