import QtQuick
import QtTest

// The globe as the window opens it: `pageStack.push` makes the page before it stands in a
// window, so how it draws is not known yet.
Item {
    id: root
    width: 900; height: 700

    ShellCase {
        name: "GlobusWindow"
        host: root

        function test_the_search_stays_shut_where_vulkan_draws() {
            var t = start("globus", null, { settings: '{"radio-browser":true}' })
            arrive(t, "globus")
            page(t).stageFile = Qt.resolvedUrl("FakeGlobe.qml")
            t.app.end("places", "ok")
            page(t).vulkan = true
            verify(!part(t, "panel").visible)
        }

        // Offscreen there is no Vulkan.
        function test_without_vulkan_escape_brings_the_bar() {
            var t = start("globus", null, { settings: '{"radio-browser":true}' })
            arrive(t, "globus")
            t.app.end("places", "ok")
            tryVerify(function () { return part(t, "panel").visible })
            var field = part(t, "words")
            field.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            // The bar takes the keys, on its way back.
            tryVerify(function () { return bar(t).shown && !field.activeFocus })
        }

        function test_not_known_is_not_without_vulkan() {
            var app = createTemporaryObject(fakeMaker, host, { settings: '{"radio-browser":true}' })
            var maker = Qt.createComponent(Qt.resolvedUrl("../modes/Globus.qml"))
            var made = createTemporaryObject(maker, null, { app: app, window: null, width: 800, height: 600 })
            verify(made, maker.errorString())
            compare(made.panel, "")
            // In a window it is known: offscreen there is no Vulkan.
            made.parent = root
            tryCompare(made, "panel", "find")
        }
    }
}
