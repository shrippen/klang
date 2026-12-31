import QtQuick
import QtQuick.Layouts
import Kante

// A card's last row: without the line under it, while nothing follows (`last`).
Item {
    default property alias row: holder.data
    property bool last: true
    Layout.fillWidth: true
    implicitHeight: holder.childrenRect.height - (last ? KanteStyle.borderWidth : 0)
    clip: true
    Item {
        id: holder
        width: parent.width
    }
}
