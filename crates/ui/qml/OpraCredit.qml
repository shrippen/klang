import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "eq.js" as Eq
import "lang.js" as Lang

// Who the profiles come from, under which licence, and where to read on, as OPRA asks of
// those who show its list.
ColumnLayout {
    spacing: KanteStyle.unit(8)

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "opraCredit"
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
        font: KanteStyle.smallFont
        text: Lang.t("Profile aus OPRA, einer offenen, gemeinschaftlich gepflegten Sammlung von Kopfhörer-Profilen (Roon Labs und Beitragende), CC BY-SA 4.0. Wer ein Profil gemacht hat, steht bei ihm.",
                     "Profiles from OPRA, an open, community-maintained collection of headphone profiles (Roon Labs and contributors), CC BY-SA 4.0. Who made a profile stands beside it.")
    }
    Flow {
        Layout.fillWidth: true
        spacing: KanteStyle.unit(8)
        KanteButton {
            objectName: "opraLink"
            size: KanteButton.Size.Small
            text: Lang.t("OPRA auf GitHub", "OPRA on GitHub")
            onClicked: Qt.openUrlExternally(Eq.OPRA_URL)
        }
        KanteButton {
            objectName: "opraLicense"
            size: KanteButton.Size.Small
            text: "CC BY-SA 4.0"
            onClicked: Qt.openUrlExternally(Eq.OPRA_LICENSE_URL)
        }
    }
}
