import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// The first start: no server yet. What klang needs, and the way in.
//
//   ┌ Welcome ─────────────────┐
//   │ klang plays … Navidrome  │
//   │ address  user  password  │
//   │ connection     [Connect] │
//   │ AudioMuse-AI is optional │
//   │               [Settings] │
//   └──────────────────────────┘
Flickable {
    id: welcome

    /** The KlangApp object. */
    property var app
    /** The settings are asked for. */
    signal settingsWanted()

    QtObject {
        id: sizes
        readonly property real widest: KanteStyle.unit(520)
        readonly property real edge: KanteStyle.unit(12)
    }

    objectName: "welcome"
    clip: true
    contentWidth: width
    contentHeight: card.implicitHeight + 2 * sizes.edge
    QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
    Wheel { target: welcome }
    onVisibleChanged: {
        if (visible) {
            Qt.callLater(rows.takeKeys)
        }
    }

    KanteSettingGroup {
        id: card
        x: (parent.width - width) / 2
        y: Math.max(sizes.edge, (welcome.height - implicitHeight) / 2)
        width: Math.min(welcome.width - 2 * sizes.edge, sizes.widest)
        title: Lang.t("Willkommen bei klang", "Welcome to klang")

        KanteText {
            objectName: "welcomeLead"
            Layout.fillWidth: true
            Layout.topMargin: sizes.edge
            wrapMode: Text.WordWrap
            color: KanteStyle.textColor
            text: Lang.t("klang spielt deine Musik von einem Navidrome-Server. Wo steht er?",
                         "klang plays your music from a Navidrome server. Where is yours?")
        }
        NavidromeRows {
            id: rows
            Layout.fillWidth: true
            app: welcome.app
            fresh: true
            onAccepted: welcome.app.reconnect()
        }
        ConnectRow {
            Layout.fillWidth: true
            app: welcome.app
        }
        KanteText {
            Layout.fillWidth: true
            Layout.topMargin: sizes.edge
            wrapMode: Text.WordWrap
            color: KanteStyle.mutedTextColor
            text: Lang.t("AudioMuse-AI ist freiwillig; du findest es in den Einstellungen.",
                         "AudioMuse-AI is optional; you find it in the settings.")
        }
        KanteButton {
            objectName: "welcomeSettings"
            Layout.alignment: Qt.AlignRight
            Layout.bottomMargin: sizes.edge
            emphasis: KanteButton.Emphasis.Quiet
            text: Lang.t("Einstellungen", "Settings")
            onClicked: welcome.settingsWanted()
        }
    }
}
