import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Kante
import "dj.js" as Dj
import "time.js" as Time

// [handle][song: a tap jumps to it][take out], before the song only
// [song][play next]. A guest of the DJ's has "✦" before its title and says why; it is
// not `selected`, which a screen reader would say. The drag handle needs what it drags as
// a child of the delegate.
FocusScope {
    id: slot

    /** The tab "Jetzt". */
    property var tab
    /** Its list. */
    property ListView view

    objectName: "row"
    width: view.width - view.leftMargin - view.rightMargin
    height: row.implicitHeight

    readonly property int key: model.key

    // The next song in this row gets neither the keys nor the tick.
    ListView.onPooled: {
        told.stop()
        var held = activeFocus
        focus = false
        if (held) {
            view.forceActiveFocus()
        }
        press.pooled()
    }

    PressGuard {
        id: press
        target: songRow
    }

    function takeKeys() {
        songRow.forceActiveFocus(Qt.TabFocusReason)
    }

    RowLayout {
        id: row
        width: slot.width
        spacing: 0

        // The handle hangs the row on the list while it is in the hand.
        onParentChanged: {
            // Not yet told its tab: it is being built.
            if (!slot.tab) {
                return
            }
            if (parent === slot.view) {
                slot.tab.pickUp(row, slot.key, model.index)
                return
            }
            slot.tab.putDown(slot.key)
        }

        Kirigami.ListItemDragHandle {
            objectName: "handle"
            visible: !slot.tab.showsPast
            implicitWidth: Kirigami.Units.iconSizes.medium
            listItem: row
            listView: slot.view
            // The song picked up, not what `from` says this row holds by now.
            onMoveRequested: function (from, to) { slot.tab.moveRow(slot.tab.held >= 0 ? slot.tab.held : slot.key, to) }
            onDragActiveChanged: slot.tab.dragging = dragActive
            // Kirigami has it from 6.33 on; before, naming it kept the page from loading.
            Component.onCompleted: {
                if ("text" in this) {
                    this.text = slot.tab.t("Verschieben", "Move")
                }
            }
        }
        KanteListRow {
            id: songRow
            objectName: "song"
            Layout.fillWidth: true
            readonly property bool guest: model.guest !== ""
            text: model.title
            subtitle: model.broken ? slot.tab.t("Nicht abspielbar", "Cannot be played")
                : guest ? Dj.said(model.guest, model.starred) + " · " + model.artist : model.artist
            meta: Time.clock(model.duration)
            rule: false
            opacity: model.broken ? KanteStyle.dimOpacity : 1
            onClicked: {
                if (!press.stale) {
                    slot.tab.app.jump(slot.key)
                }
            }

            // Empty on an own song: the row then leaves no room for it.
            KanteText {
                objectName: "djMark"
                text: songRow.guest ? "✦" : ""
                color: KanteStyle.accentTextColor
                Accessible.ignored: true
            }
        }
        KanteToolButton {
            objectName: "remove"
            visible: !slot.tab.showsPast
            display: QQC2.AbstractButton.IconOnly
            icon.name: "list-remove"
            text: slot.tab.t("Aus der Warteschlange nehmen", "Take out of the queue")
            QQC2.ToolTip.text: text
            QQC2.ToolTip.visible: hovered
            onClicked: {
                var then = slot.tab.beside(model.index)
                slot.tab.refocus = visualFocus && then ? { key: slot.key, then: then.key } : null
                slot.tab.app.queueRemove(slot.key)
            }
        }
        // The list before the song does not change by it: a tick says it was done.
        KanteToolButton {
            objectName: "again"
            visible: slot.tab.showsPast
            display: QQC2.AbstractButton.IconOnly
            icon.name: told.running ? "checkmark" : "media-playlist-append-next"
            text: slot.tab.t("Als Nächstes spielen", "Play next")
            Accessible.name: text
            QQC2.ToolTip.text: text
            QQC2.ToolTip.visible: hovered
            onClicked: {
                slot.tab.app.queueAdd(JSON.stringify([model.songId]), "next")
                told.restart()
            }
            Timer { id: told; interval: 1500 }
        }
    }
}
