import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import "lang.js" as Lang

// The volume in a page's toolbar.
Kirigami.Action {
    id: action

    /** The KlangApp object. */
    property var app
    /** Its settings, parsed. */
    property var settings: ({})

    text: Lang.t("Lautstärke", "Volume")
    displayComponent: QQC2.Slider {
        implicitWidth: Kirigami.Units.gridUnit * 7
        from: 0
        to: 1
        value: action.settings.output ? action.settings.output.volume : 0.8
        onMoved: action.app.setSetting("output.volume", JSON.stringify(value))
        Accessible.name: action.text
        QQC2.ToolTip.visible: hovered || pressed
        QQC2.ToolTip.text: Math.round(value * 100) + " %"
    }
}
