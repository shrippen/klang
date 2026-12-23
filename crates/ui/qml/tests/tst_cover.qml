import QtQuick
import QtTest
import Kante

// A cover never pops in: it fades in over the placeholder, and over the one before it.
Item {
    id: root
    width: 400
    height: 400

    TestCase {
        name: "Cover"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../Cover.qml"))
        property Component tileMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumTile.qml"))

        // A picture no test has loaded before: none comes from the cache by chance.
        property int made: 0
        function picture() {
            made++
            return "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'>"
                + "<rect width='20' height='20' fill='red' id='" + made + "'/></svg>"
        }

        function init() {
            KanteStyle.kind = KanteStyle.Kind.Kante
            KanteStyle.motion = true
        }

        function cleanupTestCase() {
            KanteStyle.kind = KanteStyle.Kind.System
        }

        function open(props) {
            var app = createTemporaryObject(fakeMaker, root)
            verify(app, fakeMaker.errorString())
            var cover = createTemporaryObject(maker, root, Object.assign({ app: app, art: "a", width: 200, height: 200 }, props || {}))
            verify(cover, maker.errorString())
            waitForRendering(cover)
            return { app: app, cover: cover }
        }

        function send(o, id, url) {
            o.app.coverReady(id, o.cover.pixels, url)
        }

        // A cover with the picture of "a" fully there.
        function shownCover(props) {
            var o = open(props)
            o.first = picture()
            send(o, "a", o.first)
            tryCompare(o.cover, "shown", true)
            return o
        }

        function before(o) { return findChild(o.cover, "before") }

        function test_a_picture_fades_in() {
            var o = open()
            send(o, "a", picture())
            tryVerify(function () { return o.cover.arrived > 0 && o.cover.arrived < 1 })
            verify(!o.cover.shown)
            tryCompare(o.cover, "shown", true)
            tryVerify(function () { return !before(o) })
        }

        function test_the_old_picture_stays_until_the_new_one_is_there() {
            var o = shownCover()
            o.cover.art = "b"
            verify(before(o))
            compare(decodeURIComponent(before(o).source), decodeURIComponent(o.first))
            wait(100)
            compare(before(o).opacity, 1)

            send(o, "b", picture())
            tryVerify(function () { return o.cover.arrived > 0 && o.cover.arrived < 1 })
            compare(before(o).opacity, 1)
            tryCompare(o.cover, "shown", true)
            tryVerify(function () { return !before(o) })
        }

        function test_without_a_picture_the_old_one_fades_out_data() {
            return [{ tag: "no art", art: null }, { tag: "failed", art: "b" }]
        }
        function test_without_a_picture_the_old_one_fades_out(data) {
            var o = shownCover()
            o.cover.art = data.art
            if (data.art) {
                send(o, data.art, "")
            }
            tryVerify(function () { var old = before(o); return old && old.opacity > 0 && old.opacity < 1 })
            tryVerify(function () { return !before(o) })
            verify(!o.cover.shown)
        }

        // A cover that failed before is never told again: the old one must not stay.
        function test_an_old_picture_is_not_held_for_ever() {
            var o = shownCover()
            o.cover.art = "b"
            tryVerify(function () { return !before(o) }, 8000)
        }

        // In a grid the name under the picture changes at once: so does the picture.
        function test_a_tile_never_shows_the_album_before() {
            var app = createTemporaryObject(fakeMaker, root)
            var tile = createTemporaryObject(tileMaker, root, { app: app, width: 200, album: { name: "A", artist: "x", cover: "a" } })
            verify(tile, tileMaker.errorString())
            var cover = findChild(tile, "tileCover")
            verify(cover)
            app.coverReady("a", cover.pixels, picture())
            tryCompare(cover, "shown", true)
            tile.album = { name: "B", artist: "x", cover: "b" }
            verify(!findChild(cover, "before"))
            compare(cover.arrived, 0)
        }

        function test_a_picture_from_the_cache_is_there_at_once() {
            var o = shownCover()
            var again = open()
            send(again, "a", o.first)
            compare(again.cover.shown, true)
        }

        function test_with_reduced_motion_it_is_there_at_once() {
            KanteStyle.motion = false
            var o = open()
            send(o, "a", picture())
            tryVerify(function () { return o.cover.arrived > 0 })
            compare(o.cover.arrived, 1)
            o.cover.art = null
            verify(!before(o) || !before(o).visible)
        }
    }
}
