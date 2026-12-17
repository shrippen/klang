import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Every other mode, one tap away.
ListView {
    id: tab

    /** {id, de, en} in the order shown. */
    property var modes: []
    signal picked(string id)

    readonly property real margin: KanteStyle.unit(20)

    objectName: "modes"
    clip: true
    leftMargin: margin
    rightMargin: margin
    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

    model: modes
    delegate: KanteListRow {
        required property var modelData
        width: tab.width - 2 * tab.margin
        text: Lang.t(modelData.de, modelData.en)
        onClicked: tab.picked(modelData.id)
    }
}
