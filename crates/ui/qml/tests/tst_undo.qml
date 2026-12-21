import QtQuick
import QtTest
import org.kde.kirigami as Kirigami

// The notice after a put on: it shows while the status says an undo is possible, and its
// button asks for the undo.
Item {
    id: root
    width: 460
    height: 800

    QtObject {
        id: fakeWindow
        property var modes: []
        function openMode(id) {}
    }

    TestCase {
        name: "Undo"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        function status(undo) {
            return JSON.stringify({ song: null, undo: undo })
        }

        function open(undo) {
            var app = createTemporaryObject(fakeMaker, root, { status: status(undo) })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, maker.errorString())
            wait(50)
            return { app: app, page: page, toast: findChild(page, "undoToast") }
        }

        function test_no_undo_no_notice() {
            var t = open(null)
            verify(t.toast)
            verify(!t.toast.shown)
        }

        function test_the_notice_shows_while_undo_is_possible_and_goes_after() {
            var t = open({ kind: "album", count: null, named: { id: "a", title: "T", album: "Neon" } })
            verify(t.toast.shown)
            compare(t.toast.title, "Neon")
            t.app.status = status(null)
            verify(!t.toast.shown)
        }

        function test_its_button_asks_for_the_undo() {
            var t = open({ kind: "songs", count: 3, named: null })
            verify(t.toast.shown)
            compare(t.toast.title.indexOf("3"), 0)
            t.toast.actionTriggered()
            compare(t.app.calls.filter(function (c) { return c.kind === "undo" }).length, 1)
        }

        function test_the_button_is_in_the_notice() {
            var t = open({ kind: "songs", count: 2, named: null })
            wait(500)
            var buttons = []
            function walk(item) {
                for (var i = 0; i < item.children.length; i++) {
                    var kid = item.children[i]
                    if (kid.visible && kid.text === t.toast.actionText) {
                        buttons.push(kid)
                    }
                    walk(kid)
                }
            }
            walk(t.toast)
            verify(buttons.length > 0)
            mouseClick(buttons[0])
            compare(t.app.calls.filter(function (c) { return c.kind === "undo" }).length, 1)
        }
    }
}
