import QtQuick
import org.kde.kirigami as Kirigami
import "lang.js" as Lang

// The menu: the player and every mode, the open one marked, then what else the window offers,
// "Quit" last.
Kirigami.GlobalDrawer {
    id: drawer

    /** [{id, de, en}] in the order shown. */
    property var modes: []
    /** The id of the open one. */
    property string current
    /** Actions below the modes. */
    property list<Kirigami.Action> more

    signal picked(string id)
    signal quitPicked

    // Marked from the first opening on: Kirigami scrolls a row on when an entry is marked while
    // the menu has no height yet, and the first entry would be out of sight.
    property bool laidOut: false
    onOpenedChanged: {
        if (opened) {
            laidOut = true
        }
    }

    title: "klang"
    isMenu: false
    modal: true
    collapsible: false
    actions: modes.map(function (mode) {
        return entry.createObject(drawer, { mode: mode })
    }).concat(Array.from(more), [quitEntry])

    Kirigami.Action {
        id: quitEntry
        text: Lang.t("Beenden", "Quit")
        icon.name: "application-exit"
        onTriggered: drawer.quitPicked()
    }

    Component {
        id: entry
        Kirigami.Action {
            property var mode
            text: Lang.t(mode.de, mode.en)
            checkable: true
            checked: drawer.laidOut && drawer.current === mode.id
            onTriggered: drawer.picked(mode.id)
        }
    }
}
