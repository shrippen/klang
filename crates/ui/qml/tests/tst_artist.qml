import QtQuick
import QtTest

// The artist page: biography, popular songs, similar artists, and what a tap on them asks for.
Item {
    id: root
    width: 700
    height: 900

    TestCase {
        name: "Artist"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../ArtistView.qml"))
        property Component pagesMaker: Qt.createComponent(Qt.resolvedUrl("../TabPages.qml"))

        property Component blank: Component { Item {} }

        function song(id) {
            return { id: id, title: "Song " + id, artist: "Ada", album: "Neon", duration: 100, cover: null }
        }
        function page(extra) {
            return JSON.stringify(Object.assign({
                id: "ar", name: "Ada", count: 1, cover: "ar_0", starred: false, rating: 0,
                albums: [{ id: "al", name: "Neon", artist: "Ada", year: 2019, cover: null }],
                bio: "Ada plays synth.",
                similar: [{ id: "ar2", name: "Bo", cover: null }, { id: "ar3", name: "Cy", cover: null }],
                top: [song("a"), song("b"), song("c")]
            }, extra || {}))
        }
        function opened(app, extra) {
            var view = createTemporaryObject(viewMaker, root, { app: app, artistId: "ar", width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            app.artist = page(extra)
            app.end("artist", "ok")
            wait(50)
            return view
        }
        function rows(view, name) {
            var found = []
            function walk(item) {
                for (var i = 0; i < item.children.length; i++) {
                    var child = item.children[i]
                    if (child.objectName === name) {
                        found.push(child)
                    }
                    walk(child)
                }
            }
            walk(view)
            return found
        }
        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call ? call.kind + " " + call.args.join(" ") : ""
        }

        function test_it_shows_bio_top_songs_and_similar_artists() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            compare(findChild(view, "bio").text, "Ada plays synth.")
            compare(rows(view, "topSong").length, 3)
            compare(rows(view, "similar").length, 2)
            verify(findChild(view, "picture").visible)
            compare(app.calls.filter(function (c) { return c.kind === "cover" && c.args[0] === "ar_0" }).length > 0, true)
        }

        function test_a_tap_on_a_popular_song_plays_the_list_from_it() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            var played = 0
            view.played.connect(function () { played++ })
            // Left of the buttons at the row's end.
            mouseClick(rows(view, "topSong")[1], 10, 10)
            compare(last(app), 'playFrom ["a","b","c"] 1 next welcome')
            compare(played, 1)
        }

        function test_what_the_server_lacks_is_left_out() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { bio: "", similar: [], top: [], cover: null })
            verify(!findChild(view, "bio").visible)
            compare(rows(view, "topSong").length, 0)
            compare(rows(view, "similar").length, 0)
            verify(!findChild(view, "picture").visible)
        }

        function test_a_long_bio_opens_with_more() {
            var app = createTemporaryObject(fakeMaker, root)
            var long = new Array(60).join("Ada plays synth all night long. ")
            var view = opened(app, { bio: long })
            var more = findChild(view, "bioMore")
            verify(more.visible)
            var shut = findChild(view, "bio").height
            mouseClick(more)
            wait(50)
            verify(findChild(view, "bio").height > shut)
        }

        // The server's words are never markup.
        function test_the_bio_is_plain_text() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { bio: "<b>Ada</b>" })
            compare(findChild(view, "bio").textFormat, Text.PlainText)
        }

        function test_a_tap_on_a_similar_artist_opens_it() {
            var app = createTemporaryObject(fakeMaker, root)
            var pages = createTemporaryObject(pagesMaker, root, { app: app, first: blank, width: root.width, height: root.height })
            verify(pages, pagesMaker.errorString())
            pages.openArtist("ar")
            app.artist = page()
            app.end("artist", "ok")
            wait(50)
            compare(pages.depth, 2)
            // The stack takes no taps while a page slides in.
            tryVerify(function () { return !findChild(pages, "pages").busy })
            mouseClick(rows(pages, "similar")[1])
            wait(50)
            compare(pages.depth, 3)
            compare(app.calls.filter(function (c) { return c.kind === "artist" }).pop().args[0], "ar3")
        }
    }
}
