import QtQuick
import QtTest
import Kante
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

        // The symbol buttons are lower than "Play"; a flow does not centre them by itself.
        function test_the_buttons_share_a_middle_line() {
            var kind = KanteStyle.kind
            KanteStyle.kind = KanteStyle.Kind.Kante
            var view = opened(createTemporaryObject(fakeMaker, root))
            var play = findChild(view, "playAlbum")
            var middle = play.y + play.height / 2
            var names = ["addAlbum", "playlistAlbum", "laterAlbum", "albumRadio", "albumHeart"]
            names.forEach(function (name) {
                var button = findChild(view, name)
                compare(button.y + button.height / 2, middle, name)
            })
            KanteStyle.kind = kind
        }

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

        function who(id, name, role, sub) { return { role: role, subRole: sub || null, id: id, name: name } }
        // Songs as `list` says: [disc, track, contributors], each with `extra` over it.
        function tracks(list, extra) {
            return list.map(function (one, i) {
                return Object.assign(song("s" + i, one[0]), { track: one[1], contributors: one[2] }, extra ? extra[i] || {} : {})
            })
        }
        function footer(view) {
            list(view).positionViewAtEnd()
            wait(50)
            return list(view).footerItem
        }
        function names(row) {
            var out = []
            var walk = function (item) {
                if (item.objectName.indexOf("link ") === 0) {
                    out.push(item.text)
                }
                for (var i = 0; i < item.children.length; i++) {
                    walk(item.children[i])
                }
            }
            walk(row)
            return out
        }

        function test_the_credits_sum_up_the_songs() {
            var app = createTemporaryObject(fakeMaker, root)
            var ada = who("ar-1", "Ada", "producer")
            var view = opened(app, { songs: tracks([
                [1, 1, [ada, who("ar-2", "Bo", "performer", "synth"), who("ar-2", "Bo", "performer", "bass")]],
                [1, 2, [who("ar-2", "Bo", "performer", "synth")]],
                [1, 5, [ada, who("", "<b>Cy</b>", "performer")]]
            ]) })
            var end = footer(view)
            compare(findChild(end, "credits").text, Lang.t("Mitwirkende", "Credits"))
            compare(names(findChild(end, "row role producer")), ["Ada (1, 5)"])
            compare(names(findChild(end, "row role performer")), ["Bo (synth 1, 2; bass 1)", "<b>Cy</b> (5)"])
            var link = findChild(end, "link artist ar-1")
            compare(link.textFormat, Text.PlainText)
            var got = []
            view.artistPicked.connect(function (id) { got.push(id) })
            mouseClick(link)
            compare(got, ["ar-1"])
            verify(!findChild(end, "link  ").enabled)
            verify(!findChild(end, "creditsMore").visible)
        }

        function test_instruments_on_the_same_songs_share_the_numbers() {
            var app = createTemporaryObject(fakeMaker, root)
            var both = [who("ar-2", "Bo", "performer", "synth"), who("ar-2", "Bo", "performer", "bass")]
            var view = opened(app, { songs: tracks([[1, 1, both], [1, 2, both], [1, 3, []]]) })
            compare(names(findChild(footer(view), "row role performer")), ["Bo (synth, bass) (1, 2)"])
        }

        // Without its number a song is still not all songs.
        function test_a_song_without_a_number_is_counted() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { songs: tracks([[1, 1, []], [1, 2, []], [1, null, [who("ar-4", "Di", "mixer")]]]) })
            compare(names(findChild(footer(view), "row role mixer")), [Lang.t("Di (1 von 3 Songs)", "Di (1 of 3 songs)")])
        }

        function test_an_instrument_on_one_song_hides_no_other_part() {
            var app = createTemporaryObject(fakeMaker, root)
            var bo = who("ar-2", "Bo", "performer")
            var view = opened(app, { songs: tracks([[1, 1, [bo, who("ar-2", "Bo", "performer", "synth")]], [1, 2, [bo]]]) })
            compare(names(findChild(footer(view), "row role performer")), [Lang.t("Bo (alle Songs; synth 1)", "Bo (all songs; synth 1)")])
        }

        // The same count is not the same song.
        function test_without_numbers_instruments_stay_apart() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { songs: tracks([[1, null, [who("ar-2", "Bo", "performer", "synth")]],
                [1, null, [who("ar-2", "Bo", "performer", "bass")]], [1, null, []]]) })
            compare(names(findChild(footer(view), "row role performer")),
                    [Lang.t("Bo (synth 1 von 3 Songs; bass 1 von 3 Songs)", "Bo (synth 1 of 3 songs; bass 1 of 3 songs)")])
        }

        function test_on_all_songs_there_are_no_numbers_and_discs_are_told() {
            var app = createTemporaryObject(fakeMaker, root)
            var ada = who("ar-1", "Ada", "producer")
            var bo = who("ar-2", "Bo", "mixer")
            var view = opened(app, { songs: tracks([[1, 1, [ada]], [2, 5, [ada, bo]]]) })
            var end = footer(view)
            compare(names(findChild(end, "row role producer")), ["Ada"])
            compare(names(findChild(end, "row role mixer")), ["Bo (2-5)"])
        }

        function test_long_credits_open_with_more() {
            var app = createTemporaryObject(fakeMaker, root)
            var all = ["composer", "lyricist", "producer", "arranger", "conductor", "mixer"].map(function (role) { return who("ar-1", "Ada", role) })
            var view = opened(app, { songs: tracks([[1, 1, all]]) })
            var end = footer(view)
            verify(findChild(end, "row role arranger"))
            compare(findChild(end, "row role mixer"), null)
            var more = findChild(end, "creditsMore")
            verify(more.visible)
            mouseClick(more)
            wait(50)
            verify(findChild(footer(view), "row role mixer"))
        }

        function test_nobody_named_no_credits() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app)
            verify(!footer(view).visible)
            // Nor an empty strip below the last song.
            compare(footer(view).height, 0)
        }

        function test_several_album_artists_are_a_link_each() {
            var app = createTemporaryObject(fakeMaker, root)
            var two = [{ id: "ar-1", name: "Ada" }, { id: "ar-2", name: "<b>Bo</b>" }]
            var view = opened(app, { artist: "Ada • Bo", artistId: "ar-1",
                songs: tracks([[1, 1, []], [1, 2, []]], [{ albumArtists: two }, { albumArtists: two }]) })
            var got = []
            view.artistPicked.connect(function (id) { got.push(id) })
            var head = list(view).headerItem
            var second = findChild(head, "artist ar-2")
            verify(second)
            compare(second.text, "<b>Bo</b>")
            compare(second.textFormat, Text.PlainText)
            mouseClick(second)
            mouseClick(findChild(head, "artist"))
            compare(got, ["ar-2", "ar-1"])
        }

        function test_one_album_artist_is_the_albums() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { artistId: "ar-1" })
            compare(findChild(view, "artist").text, "Ada")
        }

        function test_a_work_heads_its_first_song() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = opened(app, { songs: tracks([[1, 1], [1, 2], [1, 3], [1, 4]],
                [{ works: ["Fifth <b>x</b>"] }, { works: ["Fifth <b>x</b>"] }, {}, { works: ["Sixth"] }]) })
            function work(index) { return findChild(list(view).itemAtIndex(index), "work") }
            verify(work(0).visible)
            compare(work(0).text, "Fifth <b>x</b>")
            compare(work(0).textFormat, Text.PlainText)
            verify(!work(1).visible)
            verify(!work(2).visible)
            compare(work(3).text, "Sixth")
        }

    }
}
