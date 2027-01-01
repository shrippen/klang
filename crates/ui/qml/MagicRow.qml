import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// The way to Klangzauber among the settings, beside the equalizer.
KanteSettingRow {
    id: row
    /** The KlangApp object. */
    property var app
    /** "Equalizer" chosen in the popup. */
    signal setUp()

    Layout.fillWidth: true
    title: Lang.t("Klangzauber", "Sound magic")
    hint: Lang.t("Fertige Klänge mit einem Regler", "Ready-made sounds with one control")

    KanteButton {
        id: open
        objectName: "openMagic"
        text: Lang.t("Öffnen", "Open")
        onClicked: popup.openAt(open)
    }
    MagicPopup {
        id: popup
        app: row.app
        onSetUp: row.setUp()
    }
}
