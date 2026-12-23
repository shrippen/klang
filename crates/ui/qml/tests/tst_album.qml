import QtQuick
import QtTest
import "../lang.js" as Lang

// The album page: what the tags say about the release, its discs and the notes.
Item {
    id: root
    width: 700
    height: 900

    TestCase {
        name: "Album"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumView.qml"))

        readonly property var release: ({
            types: ["ep"], labels: ["Tidewater"], version: "Deluxe Edition",
            originalYear: 1998, releaseYear: 2016, genres: ["Ambient", "Drone"], moods: ["calm"],
            discs: [{ disc: 2, title: "Live <b>here</b>" }]
        })

        function song(id, disc) {
            return { id: id, title: "Song " + id, artist: "Ada", duration: 100, disc: disc }
        }
        // The view of album "al" with `extra` over its plain fields, the songs in.
        function opened(app, extra) {
            var view = createTemporaryObject(viewMaker, root, { app: app, albumId: "al", width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            app.shelf = JSON.stringify([Object.assign({ id: "al", name: "Neon", artist: "Ada", year: 2016, genre: "Jazz",
                                                        songs: [song("a", 1), song("b", 2)] }, extra || {})])
            app.end("album", "ok")
            wait(50)
            return view
        }
        function noted(app, view, text, id) {
            app.albumNotes = JSON.stringify({ id: id || "al", notes: text })
            app.end("albumNotes", text === "" ? "empty" : "ok")
            wait(50)
        }
        function list(view) { return findChild(view, "songs") }
        function disc(view, index) { return findChild(list(view).itemAtIndex(index), "disc") }

        function test_the_release_is_told_in_two_lines() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, release)
            compare(findChild(view, "facts").text, "EP · " + Lang.t("1998 (Neuauflage 2016)", "1998 (reissue 2016)") + " · Tidewater · Deluxe Edition · 3 min")
            compare(findChild(view, "tags").text, "Ambient, Drone · calm")
            compare(findChild(view, "facts").textFormat, Text.PlainText)
            compare(findChild(view, "tags").textFormat, Text.PlainText)
        }

        function test_what_the_server_lacks_is_left_out() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { year: null, genre: null })
            compare(findChild(view, "facts").text, "3 min")
            verify(!findChild(view, "tags").visible)
            noted(app, view, "")
            verify(!findChild(view, "notes").visible)
            verify(!findChild(view, "notesMore").visible)
        }

        function test_a_compilation_is_named_once() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { compilation: true })
            compare(findChild(view, "facts").text, "Compilation · 2016 · 3 min")
            var both = opened(app, { compilation: true, types: ["album", "compilation"] })
            compare(findChild(both, "facts").text, "Album, Compilation · 2016 · 3 min")
        }

        function test_a_disc_is_headed_by_its_title() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, release)
            compare(disc(view, 0).text, Lang.t("CD 1", "Disc 1"))
            compare(disc(view, 1).text, Lang.t("CD 2", "Disc 2") + " · Live <b>here</b>")
            compare(disc(view, 1).textFormat, Text.PlainText)
        }

        function test_the_notes_are_asked_after_the_songs() {
            var app = createTemporaryObject(fakeMaker, root)
            createTemporaryObject(viewMaker, root, { app: app, albumId: "al", width: root.width, height: root.height })
            compare(app.count("albumNotes"), 0)
            var view = opened(app)
            compare(app.count("albumNotes"), 1)
            compare(app.calls.filter(function (c) { return c.kind === "albumNotes" })[0].args[0], "al")
        }

        function test_long_notes_open_with_more() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            noted(app, view, new Array(60).join("Recorded at night by the water. "))
            var notes = findChild(view, "notes")
            compare(notes.textFormat, Text.PlainText)
            var more = findChild(view, "notesMore")
            verify(more.visible)
            // They come late and must not push the top of the page out of sight.
            verify(list(view).atYBeginning)
            var shut = notes.height
            mouseClick(more)
            wait(50)
            verify(notes.height > shut)
        }

        // Another album's page asked before these came; back on top the page asks again.
        function test_notes_lost_to_another_page_are_asked_again() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            var asked = app.count("albumNotes")
            view.visible = false
            app.end("albumNotes", "replaced")
            compare(app.count("albumNotes"), asked)
            view.visible = true
            compare(app.count("albumNotes"), asked + 1)
            noted(app, view, "Here after all")
            compare(findChild(view, "notes").text, "Here after all")
            view.visible = false
            view.visible = true
            compare(app.count("albumNotes"), asked + 1)
        }

        // Back on top before the answer came: the page asks as soon as it hears of the loss.
        function test_notes_lost_while_on_top_are_asked_at_once() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            app.end("albumNotes", "replaced")
            compare(app.count("albumNotes"), 2)
        }

        // A page below another one would take that one's place.
        function test_a_hidden_page_asks_when_it_shows() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(viewMaker, root, { app: app, albumId: "al", visible: false })
            app.shelf = JSON.stringify([{ id: "al", name: "Neon", songs: [song("a", 1)] }])
            app.end("album", "ok")
            compare(app.count("albumNotes"), 0)
            view.visible = true
            compare(app.count("albumNotes"), 1)
        }

        function test_another_albums_notes_are_not_shown() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            noted(app, view, "Not ours", "other")
            verify(!findChild(view, "notes").visible)
        }
    }
}
