import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

// klang's window without what needs the built program (`Main.qml` adds that): the page that
// fills it and how one gets from page to page.
//
//   PlayerPage ──modes tab──▶ mode ──bar──▶ another mode, or back to the player
//   PlayerPage (gear), mode (bar) ──▶ SettingsPage, on top ──back, Esc──▶ where one came from
Kirigami.ApplicationWindow {
    id: root

    /** The KlangApp object. */
    required property var klang
    /** What both windows hold of Milkdrop (MilkdropState), or null. */
    property var milk: null
    /** The player first ("jetzt"), then the modes: [{id, file, de, en, opens}], `file` under
     *  modes/, `opens` see modes.yaml. */
    property var modes: []
    /** The id of the open one. */
    property string mode: "jetzt"
    readonly property real ambienceFadeS: 1.5
    /** Whether modes show their bar, see `ModeBar.Policy`. */
    property int bars: ModeBar.Policy.Auto
    /** A screenshot or perf run: a page that does not load ends it. */
    property bool testRun: false
    /** The mode such a run asked for. */
    property string wanted: ""

    function t(de, en) { return Lang.t(de, en) }

    // No server was set up: the player greets until Navidrome has answered, also while one is
    // tried out. A server that is only away is no first start.
    property bool firstRun: false
    readonly property var navidrome: JSON.parse(klang.connection || "{}").navidrome || null
    onNavidromeChanged: {
        if (navidrome && navidrome.problem === "missing") {
            firstRun = true
        } else if (navidrome && navidrome.state === "ok") {
            firstRun = false
        }
    }

    // Ends klang with its service; closing the window alone lets the music play on.
    function quit() {
        klang.quit()
        Qt.quit()
    }

    PageRowKeys { row: root.pageStack }

    QuitKey {
        window: root
        onActivated: root.quit()
    }

    // Shows the mode `id` (the player: "jetzt") on a connected app.
    function begin(id) {
        pageStack.columnView.columnResizeMode = Kirigami.ColumnView.SingleColumn
        pageStack.interactive = false
        klang.start()
        beginning = true
        openMode(id)
    }

    // The ambience of the mode this window opened in is asked for once the player is there, and
    // only into silence: a window that comes back leaves the music on.
    //
    //   begin ─▶ page made ─▶ player ready ─▶ nothing plays: ambience
    property bool beginning: false
    property string awaited: ""
    readonly property bool told: klang.ready && Object.keys(JSON.parse(klang.status)).length > 0
    onToldChanged: askAwaited()
    function askAwaited() {
        if (!awaited || !told) {
            return
        }
        var id = awaited
        var now = JSON.parse(klang.status)
        awaited = ""
        if (!Coming.running(now)) {
            klang.ambience(id, ambienceFadeS)
        }
    }

    // What is heard as the mode `found` opens, decided before its page is made: what the mode
    // itself plays wins. Returns the song its page takes along, else null.
    //
    //   opens      heard            under a mode (queue waits)   silent, paused
    //   queue      goes on          toQueue                      ambience
    //   song       takes it along   toQueue, takes it along      ambience
    //   ambience   ambience         ambience                     ambience
    //
    // An internet radio goes on like a song under `queue`; `song` cannot take it along.
    // Under a mode the player says whether leaving it brings music back (`status.rests`: it does
    // not); then nothing plays that could go on.
    function arriveIn(found) {
        awaited = ""
        var first = beginning
        beginning = false
        if (found.id === "jetzt") {
            return null
        }
        if (first) {
            awaited = found.id
            askAwaited()
            return null
        }
        var now = JSON.parse(klang.status)
        var queue = JSON.parse(klang.queue)
        if (Coming.keeps(found.opens, now)) {
            // Without a scene `toQueue` does nothing.
            klang.toQueue(ambienceFadeS)
            return null
        }
        if (found.opens === "song") {
            var along = takeAlong(now, queue)
            if (along) {
                return along
            }
        }
        klang.ambience(found.id, ambienceFadeS)
        return null
    }

    // The song that sounds, else the one waiting under a mode; null while paused or silent.
    // A song heard under a scene plays on into the next one.
    function takeAlong(now, queue) {
        if (now.paused) {
            return null
        }
        if (now.song) {
            return now.song
        }
        // A station waiting under the mode would come back, not the queue's song.
        if (now.airWaits || now.rests || !Coming.overQueue(now) || typeof queue.waits !== "number") {
            return null
        }
        klang.toQueue(ambienceFadeS)
        var entry = queue.entries.find(function (e) { return e.key === queue.playing })
        return entry ? entry.song : null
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
        var carried = arriveIn(found)
        if (component.status === Component.Error) {
            showModeError(found, component.errorString())
            return
        }
        pageStack.push(component, { app: klang, window: root, carried: carried })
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

    // Over the open page, which lives on. `show`: a card to scroll to, or "".
    function openSettings(show) {
        // Over Klangzauber the settings below it, if any, come back instead of a second one.
        if (pageName() === "magic") {
            pageStack.pop()
        }
        if (pageName() !== "settings") {
            pageStack.push(Qt.resolvedUrl("SettingsPage.qml"), { app: klang, window: root, stepwise: true })
        }
        if (show) {
            pageStack.currentItem.show(show)
        }
    }

    function pageName() {
        return pageStack.currentItem ? pageStack.currentItem.objectName : ""
    }

    function openMagic() {
        if (pageName() === "magic") {
            return
        }
        pageStack.push(Qt.resolvedUrl("MagicPage.qml"), { app: klang, window: root })
    }

    function closeMagic() {
        pageStack.pop()
    }

    function closeSettings() {
        pageStack.pop()
    }

    // The core tells a new song on the desktop only while this window is not in front.
    onActiveChanged: klang.setWindowActive(active)
}
