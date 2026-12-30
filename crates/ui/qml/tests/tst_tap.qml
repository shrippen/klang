import QtQuick
import QtTest
import "../songs.js" as Songs

// A tap on a song of a list: the list from there, or that song alone.
Item {
    id: root
    width: 700
    height: 600

    TestCase {
        name: "Tap"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component albumMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumView.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))
        readonly property var songs: [{ id: "a", title: "A" }, { id: "b", title: "B" }, { id: "c", title: "C" }]

        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call ? call.kind + " " + call.args.join(" ") : ""
        }

        function test_the_setting_chooses_data() {
            return [
                { tag: "as ever", settings: {}, call: 'playFrom ["a","b","c"] 1 next welcome' },
                { tag: "off", settings: { "tap-plays-one": false }, call: 'playFrom ["a","b","c"] 1 next welcome' },
                { tag: "only this", settings: { "tap-plays-one": true }, call: 'playFrom ["b"] 0 next welcome' }
            ]
        }
        function test_the_setting_chooses(data) {
            var app = createTemporaryObject(fakeMaker, root, { settings: JSON.stringify(data.settings) })
            Songs.tap(app, songs, 1)
            compare(last(app), data.call)
        }

        // The row follows the setting, the button does not.
        function test_an_albums_row_and_its_play_button() {
            var app = createTemporaryObject(fakeMaker, root, { settings: '{"tap-plays-one":true}' })
            var view = createTemporaryObject(albumMaker, root, { app: app, albumId: "al", width: 700, height: 600 })
            verify(view, albumMaker.errorString())
            app.shelf = JSON.stringify([{ id: "al", name: "Eins", artist: "Ada", songs: songs }])
            app.end("album", "ok")
            var list = findChild(view, "songs")
            tryVerify(function () { return list.itemAtIndex(1) !== null })
            wait(50)
            var row = findChild(list.itemAtIndex(1), "song")
            row.clicked()
            compare(last(app), 'playFrom ["b"] 0 next welcome')
            view.playFrom(0)
            compare(last(app), 'playFrom ["a","b","c"] 0 next welcome')
        }

        QtObject {
            id: fakeWindow
            property var modes: []
            function arg(name, fallback) { return fallback }
            function closeSettings() {}
            function quit() {}
        }

        function test_the_settings_offer_it() {
            var app = createTemporaryObject(fakeMaker, root)
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: 360, height: 2000 })
            verify(page, pageMaker.errorString())
            wait(50)
            var choice = findChild(page, "tapSong")
            compare(choice.currentIndex, 0)
            var hint = findChild(page, "tapRow").hint
            verify(/ähnliche Songs|similar songs/.test(hint), hint)
            verify(choice.mapToItem(page, choice.width, 0).x <= 360, "narrow")
            choice.activated(1)
            compare(last(app), "setSetting tap-plays-one true")
        }
    }
}
