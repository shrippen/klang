import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// How far the library is read: a thin bar and the number.
ColumnLayout {
    id: line

    property int read: 0

    spacing: KanteStyle.unit(4)

    KanteProgressBar {
        Layout.fillWidth: true
        implicitHeight: KanteStyle.unit(4)
        indeterminate: true
    }
    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "readCount"
        Layout.alignment: Qt.AlignHCenter
        text: (line.read === 1 ? Lang.t("%1 Album gelesen", "%1 album read") : Lang.t("%1 Alben gelesen", "%1 albums read"))
            .arg(Number(line.read).toLocaleString(Qt.locale(), "f", 0))
        color: KanteStyle.mutedTextColor
    }
}
