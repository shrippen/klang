import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Every other mode, one tap away: a list, in columns where there is room.
GridView {
    id: tab

    /** {id, de, en} in the order shown. */
    property var modes: []
    /** The id of the open one, marked. */
    property string current
    signal picked(string id)

    readonly property real margin: KanteStyle.unit(20)
    readonly property real gap: KanteStyle.unit(20)
    readonly property int columns: Math.max(1, Math.floor((width - 2 * margin) / KanteStyle.unit(220)))

    objectName: "modes"
    clip: true
    leftMargin: margin
    // The gap after the last column lies in the margin.
    rightMargin: margin - gap
    cellWidth: Math.floor((width - leftMargin - rightMargin) / columns)
    cellHeight: KanteStyle.unit(40)
    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
    // The arrows move its current row.
    Wheel {
        target: tab
        keys: false
    }

    model: modes
    delegate: KanteListRow {
        required property var modelData
        width: tab.cellWidth - tab.gap
        text: Lang.t(modelData.de, modelData.en)
        selected: modelData.id === tab.current
        onClicked: tab.picked(modelData.id)
    }
}
