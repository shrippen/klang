import QtQuick
import QtTest

// The settings page: the transfer row sets `transcode`, the connect button connects anew.
Item {
    id: root
    width: 900
    height: 700

    QtObject {
        id: fakeWindow
        property int uiStyle: 1
        property int closed: 0
        property int quits: 0
        function closeSettings() { closed++ }
        function quit() { quits++ }
    }

    TestCase {
        name: "Settings"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        function make(settings) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify(settings)
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            return { app: app, page: page }
        }
        function find(item, name) {
            if (item.objectName === name) {
                return item
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                var found = find(kids[i], name)
                if (found) {
                    return found
                }
            }
            return null
        }

        function connectButton(item) {
            if (item.busy !== undefined && (item.text === "Connect" || item.text === "Verbinden")) {
                return item
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                var found = connectButton(kids[i])
                if (found) {
                    return found
                }
            }
            return null
        }

        function test_connect_connects_anew() {
            var t = make({})
            var button = connectButton(t.page)
            verify(button)
            button.clicked()
            compare(t.app.count("reconnect"), 1)
        }

        function test_the_back_button_and_escape_lead_back() {
            var t = make({})
            var before = fakeWindow.closed
            var back = findChild(t.page, "goBack")
            verify(back, "no back button")
            mouseClick(back)
            compare(fakeWindow.closed, before + 1)
            t.page.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            compare(fakeWindow.closed, before + 2)
        }

        // The last thing on the page; a line says what closing the window does instead.
        function test_quit_ends_klang() {
            var t = make({})
            var button = find(t.page.contentItem, "quit") || findChild(t.page, "quit")
            verify(button, "no quit button")
            var before = fakeWindow.quits
            button.clicked()
            compare(fakeWindow.quits, before + 1)
            var hint = findChild(t.page, "quitHint")
            verify(hint && hint.text.length > 0)
        }

        function test_a_missing_transcode_shows_original() {
            var t = make({})
            compare(find(t.page, "transfer").currentIndex, 0)
        }

        function test_the_saved_transcode_is_shown() {
            var t = make({ transcode: { format: "mp3", kbps: 320 } })
            compare(find(t.page, "transfer").currentIndex, 3)
        }

        function test_a_transcode_not_offered_shows_no_choice() {
            var t = make({ transcode: { format: "opus", kbps: 96 } })
            compare(find(t.page, "transfer").currentIndex, -1)
        }

        function test_a_choice_sets_the_transcode() {
            var t = make({})
            find(t.page, "transfer").select(2)
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind, "setSetting")
            compare(call.args[0], "transcode")
            compare(JSON.parse(call.args[1]), { format: "opus", kbps: 192 })
        }
    }
}
