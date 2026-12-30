import QtQuick
import Kante
import org.shrippen.klang
import "theme.js" as Theme

// klang's window program: one link to the service, and its windows (`Windows.qml`): the big
// one (`Main.qml`), the miniplayer (`--mini`, `--at x,y`: the click in the panel), or both.
//
// Screenshot of the miniplayer, only in a build with the feature `demo`:
// --demo --mini --shot out.png [--wait ms]
QtObject {
    id: root

    readonly property var args: Qt.application.arguments
    function option(name) {
        var i = args.indexOf(name)
        return i >= 0 && i + 1 < args.length ? args[i + 1] : ""
    }

    property list<QtObject> parts: [
        KlangApp {
            id: app
            onRaiseAsked: function (show, at) { windows.raised(show, at) }
            onQuitAsked: Qt.quit()
        },
        MilkdropState {
            id: milkdrop
            memoryFile: app.memoryFile
            fetched: app.presets
        },
        Windows {
            id: windows
            klang: app
            milk: milkdrop
            bigForm: Component { Main {} }
            // The person's choice of look, as `Main.qml` shows it.
            style: Theme.look((JSON.parse(app.settings).theme || {}).style)
            onDone: Qt.quit()
            onFailed: Qt.callLater(Qt.exit, 1)
        },
        // The player's levels arrive about 43 times a second; polling at 30 Hz keeps up.
        Timer {
            interval: 33
            running: true
            repeat: true
            onTriggered: app.poll()
        },
        Timer {
            id: shot
            interval: Number(root.option("--wait") || "4000")
            onTriggered: windows.mini.contentItem.grabToImage(function (result) {
                result.saveToFile(root.option("--shot"))
                Qt.quit()
            })
        }
    ]

    Component.onCompleted: {
        if (args.indexOf("--mini") < 0) {
            windows.openBig()
            return
        }
        windows.openMini(option("--at"))
        if (app.demoBuild && option("--shot") !== "") {
            shot.start()
        }
    }
}
