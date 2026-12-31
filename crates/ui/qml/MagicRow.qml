import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// The way to Klangzauber among the settings, beside the equalizer.
KanteSettingRow {
    id: row
    signal wanted()

    Layout.fillWidth: true
    title: Lang.t("Klangzauber", "Sound magic")
    hint: Lang.t("Fertige Klänge mit einem Regler", "Ready-made sounds with one control")

    KanteButton {
        objectName: "openMagic"
        text: Lang.t("Öffnen", "Open")
        onClicked: row.wanted()
    }
}
