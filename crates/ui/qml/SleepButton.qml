import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "commands.js" as Commands
import "time.js" as Time

// The sleep timer's button and menu.
KanteToolButton {
    id: button

    /** The KlangApp object. */
    property var app
    /** The sleep timer: {kind: "off" | "after" | "song", left: seconds or null}. */
    property var sleep: ({ kind: "off", left: null })
    /** An internet radio is on: no "until the song ends". */
    property bool live: false

    // What the timer waits for: "Sleep in 12:30", "until the song ends"; empty when off.
    readonly property string waitsFor: {
        if (sleep.kind === "song") {
            return Lang.t("Schlafzeit: bis Songende", "Sleep timer: until song ends")
        }
        if (sleep.kind === "after") {
            return Lang.t("Schlafzeit: noch ", "Sleep timer: ") + Time.clock(Math.ceil(sleep.left || 0))
        }
        return ""
    }

    // The same in few words, for beside the button.
    readonly property string waitsShort: {
        if (sleep.kind === "song") {
            return Lang.t("bis Songende", "song end")
        }
        if (sleep.kind === "after") {
            var left = Time.clock(Math.ceil(sleep.left || 0))
            return Lang.t("noch " + left, left + " left")
        }
        return ""
    }

    objectName: "sleep"
    display: QQC2.AbstractButton.IconOnly
    icon.name: "chronometer"
    text: Lang.t("Schlafzeit", "Sleep timer")
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered && !menu.visible
    onClicked: menu.open()

    // One choice of the menu; the one set is ticked.
    component SleepItem: KanteMenuItem {
        /** "off", "after" (with `minutes`) or "song". */
        property string kind: "off"
        property int minutes: 0
        // The minutes chosen are not kept: the label shows what is left.
        readonly property bool current: kind !== "after" && button.sleep.kind === kind
        iconRoom: true
        icon.name: current ? "dialog-ok" : ""
        onTriggered: button.app.sleep(kind, minutes)
    }

    QQC2.Menu {
        id: menu
        objectName: "sleepMenu"
        y: button.height
        // Moved inside the window where it would not fit: the miniplayer is small.
        margins: 0
        KantePopupSkin { popup: menu }
        Instantiator {
            model: Commands.sleeps(button.live)
            delegate: SleepItem {
                required property var modelData
                objectName: kind === "after" ? "sleep" + minutes : (kind === "off" ? "sleepOff" : "sleepSong")
                kind: modelData.kind
                minutes: modelData.minutes
                text: Lang.t(modelData.de, modelData.en)
            }
            onObjectAdded: function (index, item) { menu.insertItem(index, item) }
            onObjectRemoved: function (index, item) { menu.removeItem(item) }
        }
    }
}
