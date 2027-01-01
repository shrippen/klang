import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang

// The headphones' button: in "Jetzt", over a mode and in the miniplayer. A click opens
// `HeadphonePanel.qml`. Marked while the music follows the head; a sign in its corner says
// that the camera is on, or that it has lost the head.
KanteToolButton {
    id: button

    /** The KlangApp object. */
    property var app
    /** The player's parsed status. */
    property var status: ({})
    readonly property bool open: popup.visible
    signal setUp()

    readonly property var head: Tracking.of(status)
    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    readonly property bool headphones: !!settings.dsp && settings.dsp.hearing === "headphones"
    readonly property bool follows: headphones && !!settings.head && settings.head.follow === true
    // On speakers nothing of the head is shown: no mark, no sign, nothing said.
    readonly property bool troubled: headphones && (head.state === "lost" || head.state === "failed")
    readonly property string sign: troubled ? "dialog-warning" : headphones && Tracking.films(head) ? "camera-web" : ""
    readonly property string told: !headphones ? ""
        : (follows ? Lang.t("Headtracking an. ", "Headtracking on. ") : "") + Tracking.said(head)

    objectName: "headphones"
    display: QQC2.AbstractButton.IconOnly
    icon.name: "audio-headphones"
    text: Lang.t("Kopfhörer", "Headphones")
    checked: follows
    // `checked` only shows the mark: a tap does not toggle it.
    checkable: false
    icon.color: checked && !KanteStyle.themed ? KanteStyle.accentColor : "transparent"
    Accessible.name: text
    Accessible.description: told.trim()
    // The camera's trouble is the system's own words: never read as markup.
    QQC2.ToolTip.text: KanteStyle.tipText((text + ". " + told).trim())
    QQC2.ToolTip.visible: hovered && !popup.visible
    onClicked: popup.openAt(button)
    onVisibleChanged: visible || popup.close()

    // A ground of its own: on the marked button the sign would be lost.
    Rectangle {
        anchors { fill: sign; margins: -KanteStyle.unit(1) }
        visible: sign.visible
        radius: width / 2
        color: KanteStyle.dialogColor
    }
    Kirigami.Icon {
        id: sign
        objectName: "headSign"
        visible: button.sign !== ""
        source: button.sign
        width: KanteStyle.unit(14)
        height: width
        anchors { right: parent.right; bottom: parent.bottom; margins: KanteStyle.unit(2) }
        Accessible.ignored: true
    }

    KantePopover {
        id: popup
        objectName: "headphonesPopup"
        title: Lang.t("Kopfhörer", "Headphones")

        // In a small window (the miniplayer) it scrolls.
        Flickable {
            id: view
            width: Math.max(KanteStyle.unit(260), panel.implicitWidth)
            readonly property real room: (button.Window.height || 0) - popup.topPadding - popup.bottomPadding
                - KanteStyle.unit(40)
            height: room > 0 ? Math.min(panel.implicitHeight, room) : panel.implicitHeight
            contentHeight: panel.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            property Wheel pager: Wheel { target: view }

            HeadphonePanel {
                id: panel
                width: view.width
                app: button.app
                status: button.status
                onSetUp: {
                    popup.close()
                    button.setUp()
                }
            }
        }
    }
}
