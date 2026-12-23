import QtQuick
import Kante
import ".."
import "../begun.js" as Begun
import "../comingqueue.js" as Coming

// "Am Bahnsteig": the queues laid aside wait there; a tap takes one up where it stopped.
// Empty, it is not there.
Item {
    id: platform

    /** The Linie page. */
    required property var host

    readonly property var begun: host.app ? JSON.parse(host.app.begun) : []
    readonly property real thumb: KanteStyle.unit(36)

    visible: begun.length > 0
    implicitHeight: visible ? heading.height + list.height + KanteStyle.unit(14) : 0

    // The platform's edge.
    Rectangle {
        width: parent.width
        height: KanteStyle.unit(3)
        color: KanteStyle.frameColor
    }
    KanteSectionLabel {
        id: heading
        x: platform.host.margin
        y: KanteStyle.unit(8)
        width: parent.width - 2 * x
        text: platform.host.t("Am Bahnsteig", "At the platform")
    }
    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; leftMargin: platform.host.margin; rightMargin: platform.host.margin }
        y: heading.y + heading.height
        height: KanteStyle.unit(48)
        orientation: ListView.Horizontal
        spacing: KanteStyle.unit(12)
        clip: true
        model: platform.begun
        Wheel {
            target: list
            keys: false
        }
        SideWheel {
            view: list
        }

        delegate: Rectangle {
            id: card
            required property var modelData

            function takeUp() { platform.host.app.takeUp(modelData.id) }

            objectName: "platformCard"
            width: KanteStyle.unit(240)
            height: list.height
            color: mouse.containsMouse ? KanteStyle.sunkenColor : "transparent"
            border.width: KanteStyle.unit(activeFocus ? 2 : 1)
            border.color: activeFocus ? KanteStyle.focusColor : KanteStyle.frameColor
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: Begun.title(modelData) + ", " + modelData.song.title
            Accessible.onPressAction: takeUp()
            Keys.onReturnPressed: takeUp()
            Keys.onSpacePressed: takeUp()

            Cover {
                id: art
                x: KanteStyle.unit(6)
                anchors.verticalCenter: parent.verticalCenter
                width: platform.thumb
                height: platform.thumb
                app: platform.host.app
                art: card.modelData.song.cover || null
                cut: KanteStyle.chamferSmall
            }
            Column {
                anchors { left: art.right; right: parent.right; verticalCenter: parent.verticalCenter; margins: KanteStyle.unit(8) }
                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: Begun.title(card.modelData)
                    color: KanteStyle.textColor
                    font: KanteStyle.defaultFont
                }
                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: card.modelData.song.title + " · " + Coming.clock(card.modelData.position)
                    color: KanteStyle.mutedTextColor
                    font: KanteStyle.smallFont
                }
            }
            MouseArea {
                id: mouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: card.takeUp()
            }
        }
    }
}
