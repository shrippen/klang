import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// What every mode is: a page that fills the window, its own world drawn inside, and the
// thought behind it one tap away. A mode sets `thought` and `needs` and draws into the page.
Kirigami.Page {
    id: page

    /** The KlangApp object (properties: status, level, beats, catalog, shelf, …). */
    property var app
    /** The window, for its size and `t`. */
    property var window
    /** Why this mode exists: what it says about music. */
    property string thought: ""
    /** What it needs from Navidrome and AudioMuse-AI. */
    property string needs: ""

    /** The player's status, parsed once per change. */
    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var song: status.song || null

    function t(de, en) { return Lang.t(de, en) }

    padding: 0
    globalToolBarStyle: Kirigami.ApplicationHeaderStyle.ToolBar
    background: Rectangle { color: KanteStyle.backgroundColor }
    KanteScope { target: page }

    readonly property bool paused: status.paused === true
    readonly property var settings: app ? JSON.parse(app.settings) : ({})

    // Every mode can at least pause and set the volume, whatever else it offers.
    actions: [
        Kirigami.Action {
            text: page.paused ? page.t("Weiter", "Play") : page.t("Pause", "Pause")
            icon.name: page.paused ? "media-playback-start" : "media-playback-pause"
            enabled: page.song !== null
            onTriggered: page.paused ? page.app.resume() : page.app.pause()
        },
        Kirigami.Action {
            text: page.t("Lautstärke", "Volume")
            displayComponent: QQC2.Slider {
                implicitWidth: Kirigami.Units.gridUnit * 7
                from: 0
                to: 1
                value: page.settings.output ? page.settings.output.volume : 0.8
                onMoved: page.app.setSetting("output.volume", JSON.stringify(value))
                Accessible.name: page.t("Lautstärke", "Volume")
                QQC2.ToolTip.visible: hovered || pressed
                QQC2.ToolTip.text: Math.round(value * 100) + " %"
            }
        },
        Kirigami.Action {
            text: page.t("Gedanke", "The idea")
            icon.name: "help-about"
            onTriggered: thoughtDialog.open()
        }
    ]

    Thought {
        id: thoughtDialog
        title: page.title
        thought: page.thought
        needs: page.needs
    }

    // A problem the person can act on (no server, nothing analysed) shows over the mode.
    Kirigami.InlineMessage {
        z: 10
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: Kirigami.Units.largeSpacing }
        visible: page.app && page.app.trouble !== ""
        type: Kirigami.MessageType.Warning
        text: page.app ? page.app.trouble : ""
        showCloseButton: true
    }
}
