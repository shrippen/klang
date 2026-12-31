import QtQuick
import QtTest
import "../framerate.js" as Rate

// The setting `frame-rate`: how many pictures a second 3D scenes and Milkdrop draw.
Item {
    id: root
    width: 900
    height: 700

    QtObject {
        id: fakeWindow
        function closeSettings() {}
        function quit() {}
    }

    TestCase {
        name: "FrameRate"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        function test_what_an_item_is_told() {
            compare(Rate.limit("{}"), 60)
            compare(Rate.limit(""), 60)
            compare(Rate.limit(JSON.stringify({ "frame-rate": "30" })), 30)
            compare(Rate.limit(JSON.stringify({ "frame-rate": "120" })), 120)
            // 0: as the screen.
            compare(Rate.limit(JSON.stringify({ "frame-rate": "screen" })), 0)
        }

        function test_the_settings_offer_the_four_and_write_the_choice() {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify({ "frame-rate": "120" })
            var page = createTemporaryObject(pageMaker, root,
                                             { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            var choice = findChild(page, "frameRate")
            verify(choice)
            compare(choice.model.length, 4)
            compare(choice.currentIndex, 2)

            choice.activated(3)
            compare(app.calls.filter(function (c) { return c.kind === "setSetting" }).pop().args,
                    ["frame-rate", JSON.stringify("screen")])
        }
    }
}
