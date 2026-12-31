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

    // "Connect" was tried: from then on a missing address is said.
    property bool tried: false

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
    // Not only on a change: the page may be made with the greeting already due.
    function focusAddress() {
        if (visible) {
            Qt.callLater(rows.takeKeys)
        }
    }
    onVisibleChanged: focusAddress()
    Component.onCompleted: focusAddress()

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
            text: Lang.t("klang spielt deine Musik von einem Navidrome-Server. Trag ihn hier ein.",
                         "klang plays your music from a Navidrome server. Enter it here.")
        }
        NavidromeRows {
            id: rows
            Layout.fillWidth: true
            app: welcome.app
            fresh: !welcome.tried
            roomy: true
            onAccepted: {
                welcome.tried = true
                welcome.app.reconnect()
            }
        }
        ConnectRow {
            Layout.fillWidth: true
            app: welcome.app
            onAsked: welcome.tried = true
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
