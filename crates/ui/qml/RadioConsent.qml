import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// What goes out with the list of the world's radios, and the person's yes to it; before
// that nothing is asked. For the mode that shows the list and for the settings.
ColumnLayout {
    id: consent

    property var app
    signal agreed()

    spacing: Kirigami.Units.largeSpacing

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "radioConsentText"
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        text: Lang.t("klang lädt die Senderliste von Radio Browser, einem freien Verzeichnis, und erneuert sie höchstens wöchentlich. Radio Browser und jeder Sender, den du hörst, sehen dabei deine IP-Adresse. An Radio Browser wird nicht gemeldet, was du hörst.",
                     "klang loads the station list from Radio Browser, a free directory, and renews it at most weekly. Radio Browser and every station you listen to see your IP address. Radio Browser is not told what you listen to.")
    }
    KanteButton {
        objectName: "radioConsentAgree"
        text: Lang.t("Einverstanden", "I agree")
        onClicked: {
            consent.app.setSetting("radio-browser", JSON.stringify(true))
            consent.agreed()
        }
    }
}
