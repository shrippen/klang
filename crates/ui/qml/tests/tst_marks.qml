import QtQuick
import QtTest

// Heart and stars: what they show, what a tap or a key asks for.
Item {
    id: root
    width: 700
    height: 600

    TestCase {
        name: "Marks"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component heartMaker: Qt.createComponent(Qt.resolvedUrl("../HeartButton.qml"))
        property Component starsMaker: Qt.createComponent(Qt.resolvedUrl("../StarPicker.qml"))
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
        function star(picker, number) {
            return picker.children.filter(function (child) { return child.number === number })[0]
        }

        function test_the_heart_turns() {
            var t = make(heartMaker, { what: "album", item: { id: "al", starred: true } })
            verify(t.item.given)
            mouseClick(t.item)
            compare(last(t.app), "unstar album al")
            // The app's word lies over the album's own.
            t.app.marks = JSON.stringify({ al: { starred: false } })
            verify(!t.item.given)
            mouseClick(t.item)
            compare(last(t.app), "star album al")
        }

        function test_stars_are_given_and_taken_back() {
            var t = make(starsMaker, { item: { id: "s", rating: 2 } })
            compare(t.item.value, 2)
            mouseClick(star(t.item, 4))
            compare(last(t.app), "rate song s 4")
            t.app.marks = JSON.stringify({ s: { rating: 4 } })
            compare(t.item.value, 4)
            mouseClick(star(t.item, 4))
            compare(last(t.app), "rate song s 0")
        }

        function test_the_arrow_keys_give_stars() {
            var t = make(starsMaker, { item: { id: "s", rating: 5 } })
            t.item.forceActiveFocus()
            keyClick(Qt.Key_Right)
            compare(t.app.calls.length, 0, "more than five")
            keyClick(Qt.Key_Left)
            compare(last(t.app), "rate song s 4")
        }

        // A heart given says nothing of the stars.
        function test_a_mark_without_stars_leaves_them() {
            var t = make(starsMaker, { item: { id: "s", rating: 3 } })
            t.app.marks = JSON.stringify({ s: { starred: true } })
            compare(t.item.value, 3)
        }

        // A tap on a row's heart does not play the row.
        function test_the_album_page_marks_the_album_and_its_songs() {
            var t = make(albumMaker, { albumId: "al", width: 700, height: 600 })
            t.app.shelf = JSON.stringify([{ id: "al", name: "Neon", artist: "Ada", artistId: "ar", cover: null, starred: false, rating: 0,
                songs: [{ id: "one", title: "One", artist: "Ada", duration: 60, track: 1, starred: false, rating: 1 }] }])
            t.app.end("album", "ok")
            wait(50)
            mouseClick(findChild(t.item, "albumHeart"))
            compare(last(t.app), "star album al")
            mouseClick(star(findChild(t.item, "albumStars"), 5))
            compare(last(t.app), "rate album al 5")

            var row = findChild(t.item, "song")
            mouseClick(findChild(row, "heart"))
            compare(last(t.app), "star song one")
            verify(findChild(row, "stars").visible)
            mouseClick(star(findChild(row, "stars"), 3))
            compare(last(t.app), "rate song one 3")
            compare(t.app.count("playFrom"), 0)
            t.item.width = 400
            verify(!findChild(row, "stars").visible, "no room for the name")
            verify(findChild(row, "heart").visible)
        }

        function test_the_artist_page_marks_the_artist() {
            var t = make(artistMaker, { artistId: "ar", width: 700, height: 600 })
            verify(!findChild(t.item, "artistHeart").visible, "not loaded yet")
            t.app.artist = JSON.stringify({ id: "ar", name: "Ada", count: 0, cover: null, starred: false, rating: 0, albums: [] })
            t.app.end("artist", "ok")
            wait(50)
            mouseClick(findChild(t.item, "artistHeart"))
            compare(last(t.app), "star artist ar")
            mouseClick(star(findChild(t.item, "artistStars"), 4))
            compare(last(t.app), "rate artist ar 4")
        }
    }
}
