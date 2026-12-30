import QtQuick
import QtTest
import QtCore
import ".."
import "../theme.js" as Theme

// What the window keeps: the file `KlangApp.memoryFile` names, for every page alike.
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Memory"
        host: root

        property int files: 0
        property Component milkMaker: Qt.createComponent(Qt.resolvedUrl("../MilkdropState.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        function memory() {
            files++
            return StandardPaths.writableLocation(StandardPaths.CacheLocation) + "/memory-test-" + Date.now() + "-" + files + ".conf"
        }

        // As `Main.qml`'s `ui`.
        Component {
            id: ui
            Settings {
                category: "ui"
                property string mode: "jetzt"
                property string visual: "night"
            }
        }
        property Component mirror: Qt.createComponent(Qt.resolvedUrl("../VisualMirror.qml"))

        function test_a_mode_keeps_its_memory_in_the_windows_file() {
            var file = memory()
            var first = open("Sternbild", { memoryFile: file })
            var keep = findChild(first.page, "memory")
            verify(keep, "the mode's Settings")
            compare(String(keep.location), file)
            keep.sky = "[ ]"
            first.page.destroy()
            wait(700) // Settings writes a moment later

            var again = open("Sternbild", { memoryFile: file })
            compare(findChild(again.page, "memory").sky, "[ ]")
        }

        // Qt writes all of an object's values when one changes: two that share a key
        // (`visual`, mirrored by `Main.qml`) must hold the same.
        function test_two_on_one_file_keep_each_others_values() {
            var file = memory()
            var one = createTemporaryObject(ui, root, { location: file })
            var milk = createTemporaryObject(milkMaker, root, { memoryFile: file })
            var bound = createTemporaryObject(mirror, root, { target: milk })
            bound.value = Qt.binding(function () { return one.visual })
            wait(700) // a new file first gets the defaults of both
            one.visual = "prism"
            wait(700)
            milk.damped = true
            wait(700)
            one.mode = "garten"
            wait(700)
            bound.destroy()
            one.destroy()
            milk.destroy()
            wait(50)

            var after = createTemporaryObject(ui, root, { location: file })
            var kept = createTemporaryObject(milkMaker, root, { memoryFile: file })
            compare(after.visual, "prism")
            compare(after.mode, "garten")
            compare(kept.damped, true)
        }

        function test_the_style_is_a_word_data() {
            return [
                { tag: "system", word: "system", look: 0 },
                { tag: "kante", word: "kante", look: Theme.KANTE },
                { tag: "light", word: "kante-light", look: 2 },
                { tag: "own", word: "own", look: Theme.OWN },
                { tag: "unknown", word: "neon", look: Theme.KANTE },
                { tag: "none", word: undefined, look: Theme.KANTE }
            ]
        }
        function test_the_style_is_a_word(data) {
            compare(Theme.look(data.word), data.look)
        }

        QtObject {
            id: window
            function arg(name, fallback) { return fallback }
        }

        // An unknown word shows as Kante and stays until the person chooses.
        function test_the_settings_page_reads_and_writes_the_word() {
            var app = createTemporaryObject(fakeMaker, root, { settings: JSON.stringify({ theme: { style: "neon" } }) })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: window, width: 900, height: 2000 })
            verify(page, pageMaker.errorString())
            wait(50)
            var style = findChild(page, "styleChoice")
            compare(style.currentIndex, Theme.KANTE)
            compare(app.count("setSetting"), 0)
            style.activated(Theme.OWN)
            compare(app.calls.filter(function (c) { return c.kind === "setSetting" })
                .map(function (c) { return c.args.join("=") }).join(" "), 'theme.style="own"')
        }
    }
}
