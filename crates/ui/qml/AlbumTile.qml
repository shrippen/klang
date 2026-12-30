import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante

// An album among others: its cover, its name and a line below it.
QQC2.AbstractButton {
    id: tile

    /** The KlangApp object. */
    property var app
    property var album: ({})
    property string caption: album.artist || ""

    objectName: "album"
    text: album.name || ""
    Accessible.name: text + ", " + caption
    QQC2.ToolTip.text: KanteStyle.tipText(Accessible.name)
    QQC2.ToolTip.visible: hovered

    contentItem: ColumnLayout {
        spacing: KanteStyle.unit(4)
        Cover {
            objectName: "tileCover"
            // Never the album before under this one's name.
            change: Cover.Change.AtOnce
            Layout.fillWidth: true
            Layout.preferredHeight: width
            app: tile.app
            art: tile.album.cover || null
            opacity: tile.hovered || tile.down ? KanteStyle.dimOpacity : 1
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: tile.text
            elide: Text.ElideRight
            color: KanteStyle.textColor
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: tile.caption
            elide: Text.ElideRight
            font: Kirigami.Theme.smallFont
            color: KanteStyle.mutedTextColor
        }
    }
    background: Rectangle {
        color: "transparent"
        border.width: tile.visualFocus ? 2 : 0
        border.color: KanteStyle.focusColor
    }
}
