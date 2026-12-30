import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// A long text from the server, cut after some lines until asked for more. The page keeps
// whether it is open: a header holding this may be built anew.
ColumnLayout {
    id: long

    /** The objectName of the text; of its button: name + "More". */
    property string name
    property string text
    property int lines: 4
    property bool open: false
    signal toggled()

    spacing: KanteStyle.unit(4)

    QQC2.Label {
        id: body
        objectName: long.name
        Layout.fillWidth: true
        visible: text !== ""
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        maximumLineCount: long.open ? 1000 : long.lines
        elide: Text.ElideRight
        text: long.text
    }
    Kirigami.LinkButton {
        textFormat: Text.PlainText
        objectName: long.name + "More"
        visible: body.truncated || long.open
        text: long.open ? Lang.t("weniger", "less") : Lang.t("mehr", "more")
        onClicked: long.toggled()
    }
}
