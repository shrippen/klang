import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// The thought behind a mode: what it claims about listening, and what it needs.
KanteDialog {
    id: dialog
    property string thought: ""
    property string needs: ""

    size: KanteDialog.Size.Small
    standardButtons: QQC2.Dialog.Close

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: dialog.thought
            wrapMode: Text.WordWrap
            color: KanteStyle.textColor
        }
        KanteSectionLabel {
            Layout.fillWidth: true
            text: Lang.t("Braucht", "Needs")
        }
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: dialog.needs
            wrapMode: Text.WordWrap
            color: KanteStyle.mutedTextColor
        }
    }
}
