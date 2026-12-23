import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// klang's window without what needs the built program (`Main.qml` adds that): the page that
// fills it and how one gets from page to page.
//
//   PlayerPage ──modes tab──▶ mode ──bar──▶ another mode, or back to the player
//   PlayerPage (gear), mode (bar) ──▶ SettingsPage, on top ──back, Esc──▶ where one came from
Kirigami.ApplicationWindow {
    id: root

    /** The KlangApp object. */
    required property var klang
    /** The player first ("jetzt"), then the modes: [{id, file, de, en}], `file` under modes/. */
    property var modes: []
    /** The id of the open one. */
    property string mode: "jetzt"
    /** Whether modes show their bar, see `ModeBar.Policy`. */
    property int bars: ModeBar.Policy.Auto
    /** A screenshot or perf run: a page that does not load ends it. */
    property bool testRun: false
    /** The mode such a run asked for. */
    property string wanted: ""

    function t(de, en) { return Lang.t(de, en) }

    // Ends klang with its service; closing the window alone lets the music play on.
    function quit() {
        klang.quit()
        Qt.quit()
    }

    QuitKey {
        window: root
        onActivated: root.quit()
    }

    // Shows the mode `id` (the player: "jetzt") on a connected app.
    function begin(id) {
        pageStack.columnView.columnResizeMode = Kirigami.ColumnView.SingleColumn
        pageStack.interactive = false
        klang.start()
        openMode(id)
    }

    function modeOf(id) {
        for (var i = 0; i < modes.length; i++) {
            if (modes[i].id === id) {
                return modes[i]
            }
        }
        return modes[0]
    }

    function openMode(id) {
        var found = modeOf(id)
        // A screenshot or perf run of a mode asked for that does not exist must not measure
        // another. (The last mode remembered may be one this build lacks: that falls back.)
        if (found.id !== id && id === wanted && testRun) {
            console.error("mode " + id + " does not exist")
            Qt.callLater(Qt.exit, 1)
            return
        }
        mode = found.id
        pageStack.clear()

        // Load the page by hand: pageStack.push(url) swallows a QML error and shows nothing.
        var url = Qt.resolvedUrl("modes/" + found.file + ".qml")
        var component = Qt.createComponent(url)
        if (component.status === Component.Loading) {
            component.statusChanged.connect(function () { pushMode(component, found) })
            return
        }
        pushMode(component, found)
    }

    function pushMode(component, found) {
        if (component.status === Component.Loading) {
            return
        }
        if (component.status === Component.Error) {
            showModeError(found, component.errorString())
            return
        }
        pageStack.push(component, { app: klang, window: root })
    }

    // Tells the person which mode failed and why; screenshot and perf runs stop with exit
    // code 1 instead of waiting for a page that never comes (tools/modes-check.sh).
    function showModeError(found, message) {
        console.error("mode " + found.id + " does not load:\n" + message)
        pageStack.push(modeError, { app: klang, window: root, title: root.t(found.de, found.en), message: message })
        if (testRun) {
            Qt.callLater(Qt.exit, 1)
        }
    }

    // A mode page too: its bar leads away.
    Component {
        id: modeError
        ModePage {
            property string message
            KanteEmptyState {
                anchors.centerIn: parent
                width: Math.min(parent.width, Kirigami.Units.gridUnit * 30)
                title: root.t("Dieser Modus lässt sich nicht laden", "This mode does not load")
                text: message
            }
        }
    }

    // Over the open page, which lives on.
    function openSettings() {
        if (pageStack.currentItem && pageStack.currentItem.objectName === "settings") {
            return
        }
        pageStack.push(Qt.resolvedUrl("SettingsPage.qml"), { app: klang, window: root })
    }

    function closeSettings() {
        pageStack.pop()
    }

    // The core tells a new song on the desktop only while this window is not in front.
    onActiveChanged: klang.setWindowActive(active)
}
