import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "connection.js" as Connection

// A server's address; its mark, once asked, before it so the fields stay in line.
RowLayout {
    id: address

    /** The server's answer in `app.connection`. */
    property var check
    /** The address set. */
    property string value
    property alias field: input

    signal edited(string text)
    /** Enter, after `edited`. */
    signal accepted()

    spacing: Kirigami.Units.smallSpacing

    QQC2.Label {
        visible: text !== ""
        text: Connection.failed(address.check) ? "✕" : address.check && address.check.state === "ok" ? "✓" : ""
        color: Connection.failed(address.check) ? KanteStyle.negativeTextColor : KanteStyle.positiveTextColor
    }
    KanteTextField {
        id: input
        text: address.value
        onEditingFinished: address.edited(text)
        // `editingFinished` comes after `accepted`.
        onAccepted: Qt.callLater(address.accepted)
    }
}
