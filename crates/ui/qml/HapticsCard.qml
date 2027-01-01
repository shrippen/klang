import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante

// The settings' card "Haptics": the address of Intiface Central, its state and the devices.
KanteSettingGroup {
    id: card

    /** The settings page: it reads and sets. */
    required property var page

    title: card.page.t("Haptik", "Haptics")

    KanteSettingRow {
        Layout.fillWidth: true
        title: "Intiface Central"
        hint: card.page.t("Leer: aus. Z. B. ws://127.0.0.1:12345", "Empty: off. E.g. ws://127.0.0.1:12345")
        KanteTextField {
            text: card.page.get("haptics.url", "")
            onEditingFinished: card.page.set("haptics.url", text)
        }
    }
    KanteSettingRow {
        Layout.fillWidth: true
        title: card.page.t("Haptik-Verbindung", "Haptics connection")
        hint: card.page.haptikSaid()
        KanteButton {
            text: card.page.t("Verbinden", "Connect")
            enabled: card.page.app && card.page.app.ready
            onClicked: card.page.app.connectHaptik()
        }
    }
    LastRow {
        KanteSettingRow {
            width: parent.width
            title: card.page.t("Geräte", "Devices")
            hint: card.page.devices.length === 0
                ? card.page.t("Keine. In Intiface Central nach Geräten suchen lassen.", "None. Let Intiface Central scan for devices.")
                : card.page.devices.map(function (d) { return d.name }).join(", ")
            QQC2.Label {
                textFormat: Text.PlainText
                text: card.page.devices.length
                color: KanteStyle.mutedTextColor
            }
        }
    }
}
