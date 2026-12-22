import QtQuick
import QtTest

// The list "listen later": the toggle on an album's page.
Item {
    id: root
    width: 700
    height: 600

    TestCase {
        name: "Later"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component albumMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumView.qml"))

        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call ? call.kind + " " + call.args.join(" ") : ""
        }

        function test_the_toggle_notes_and_unnotes_the_album() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(albumMaker, root, { app: app, albumId: "al", width: 700, height: 600 })
            verify(view, albumMaker.errorString())
            app.shelf = JSON.stringify([{ id: "al", name: "Neon", artist: "Ada", artistId: "ar", cover: null, songs: [{ id: "one", title: "One", artist: "Ada", duration: 60, track: 1 }] }])
            app.end("album", "ok")
            wait(50)

            var button = findChild(view, "laterAlbum")
            verify(button.visible)
            verify(!button.checked)
            mouseClick(button)
            compare(last(app), "noteLater al")

            // The app says it is noted now.
            app.laterIds = JSON.stringify(["x", "al"])
            verify(button.checked)
            mouseClick(button)
            compare(last(app), "unnoteLater al")

            app.laterIds = "[]"
            verify(!button.checked)
        }
    }
}
