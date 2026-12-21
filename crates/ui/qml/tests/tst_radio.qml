import QtQuick
import QtTest

// The radio button of an album and an artist: where it shows, what a tap asks for.
Item {
    id: root
    width: 700
    height: 600

    TestCase {
        name: "Radio"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component albumMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumView.qml"))
        property Component artistMaker: Qt.createComponent(Qt.resolvedUrl("../ArtistView.qml"))

        function make(maker, properties) {
            var app = createTemporaryObject(fakeMaker, root)
            var item = createTemporaryObject(maker, root, Object.assign({ app: app }, properties))
            verify(item, maker.errorString())
            return { app: app, item: item }
        }
        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call ? call.kind + " " + call.args.join(" ") : ""
        }
        function loadAlbum(t) {
            t.app.shelf = JSON.stringify([{ id: "al", name: "Eins", artist: "Ada", songs: [{ id: "s1", title: "A", track: 1 }] }])
            t.app.end("album", "ok")
            wait(50)
        }

        function test_an_album_starts_its_radio() {
            var t = make(albumMaker, { albumId: "al", width: 700, height: 600 })
            loadAlbum(t)
            var played = 0
            t.item.played.connect(function () { played++ })
            mouseClick(findChild(t.item, "albumRadio"))
            compare(last(t.app), "radio album al")
            compare(played, 1)
        }

        function test_an_artist_starts_its_radio() {
            var t = make(artistMaker, { artistId: "ar", width: 700, height: 600 })
            t.app.artist = JSON.stringify({ id: "ar", name: "Ada", count: 0, cover: null, starred: false, rating: 0, albums: [] })
            t.app.end("artist", "ok")
            wait(50)
            var played = 0
            t.item.played.connect(function () { played++ })
            mouseClick(findChild(t.item, "artistRadio"))
            compare(last(t.app), "radio artist ar")
            compare(played, 1)
        }

        function test_no_radio_without_audiomuse() {
            var t = make(albumMaker, { albumId: "al", width: 700, height: 600 })
            t.app.muse = false
            loadAlbum(t)
            verify(!findChild(t.item, "albumRadio").visible)
        }
    }
}
