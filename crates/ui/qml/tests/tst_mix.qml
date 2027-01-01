import QtQuick
import QtTest
import "../lang.js" as Lang
import "../commands.js" as Commands

// "Mischung": two ends chosen, a way looked over, played or saved; and the ways in.
Item {
    id: root
    width: 1100
    height: 760

    QtObject {
        id: fakeWindow
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }]
        function openMode(id) {}
    }

    TestCase {
        name: "Mix"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../MixPage.qml"))
        property Component startMaker: Qt.createComponent(Qt.resolvedUrl("../StartView.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        function song(id) { return { id: id, title: "Title " + id, artist: "Ada", cover: "c-" + id, duration: 100 } }
        function way(ids, same) { return JSON.stringify({ songs: ids.map(song), same: !!same }) }

        function opened() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(viewMaker, root, { app: app, width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            wait(50)
            return { app: app, view: view }
        }
        function part(t, name) {
            var item = findChild(t.view, name)
            verify(item, name)
            return item
        }
        function asked(app, kind) { return app.calls.filter(function (c) { return c.kind === kind }) }

        // Types into one end and takes the first hit.
        function choose(t, end, found) {
            var field = findChild(part(t, end), "endField")
            field.forceActiveFocus()
            keyClick(Qt.Key_M)
            tryVerify(function () { return asked(t.app, "find").length > 0 && findChild(t.view, end).request > 0 })
            t.app.found = JSON.stringify(found)
            t.app.end("find", "ok")
            keyClick(Qt.Key_Return)
        }
        function hits(artists, albums, songs) { return { artists: artists, albums: albums, songs: songs } }

        function ends(t) {
            choose(t, "from", hits([], [], [song("a")]))
            choose(t, "to", hits([{ id: "ar", name: "Mira", count: 2, cover: null }], [], [song("b")]))
        }
        function listed(t) {
            var list = part(t, "mixSongs")
            return JSON.parse(t.view.ids()).length === list.count ? JSON.parse(t.view.ids()) : null
        }
        function found(t) {
            ends(t)
            mouseClick(part(t, "search"))
            t.app.way = way(["a", "x", "y", "z"])
            t.app.end("way", "ok")
            wait(50)
        }

        function test_two_ends_and_a_length_are_asked_for() {
            var t = opened()
            verify(!part(t, "search").enabled)
            ends(t)
            mouseClick(part(t, "length 20"))
            mouseClick(part(t, "search"))
            compare(asked(t.app, "way").pop().args, ["song", "a", "artist", "ar", 20, "sound"])
        }

        function test_the_way_is_looked_over_before_it_plays() {
            var t = opened()
            found(t)
            compare(asked(t.app, "playFrom").length, 0)
            compare(part(t, "mixTitle").text, "Title a → Mira")
            compare(part(t, "mixCount").text, Lang.t("4 von 10 Songs", "4 of 10 songs"))
            compare(listed(t), ["a", "x", "y", "z"])

            var list = part(t, "mixSongs")
            mouseClick(findChild(list.itemAtIndex(1), "takeOut"))
            compare(listed(t), ["a", "y", "z"])

            mouseClick(part(t, "playWay"))
            var call = asked(t.app, "playFrom").pop()
            compare(call.args, [JSON.stringify(["a", "y", "z"]), 0, "next", "never"])
        }

        // Taking out by keyboard keeps the place: the row that moves up, or the one above.
        function test_the_focus_goes_on_to_the_next_row() {
            var t = opened()
            found(t)
            var list = part(t, "mixSongs")
            var takeOut = function (at, then) {
                findChild(list.itemAtIndex(at), "takeOut").forceActiveFocus()
                keyClick(Qt.Key_Space)
                tryVerify(function () {
                    var row = list.itemAtIndex(Math.min(at, list.count - 1))
                    return row !== null && row.activeFocus && row.songId === then
                }, 1000, "focus on " + then)
            }
            takeOut(1, "y")
            takeOut(2, "y")
        }

        // Every button stays on the page, narrow and wide.
        function test_it_fits_narrow_and_wide_data() {
            return [{ tag: "narrow", width: 460 }, { tag: "wide", width: 1100 }]
        }
        function test_it_fits_narrow_and_wide(data) {
            var t = opened()
            t.view.width = data.width
            wait(50)
            var inside = function (item) {
                var x = item.mapToItem(t.view, 0, 0).x
                verify(item.width > 0 && x >= 0 && x + item.width <= data.width, item.objectName + " at " + x + ", " + item.width)
            }
            ends(t)
            var form = ["from", "to", "length 10", "length 40", "search"]
            form.forEach(function (name) { inside(part(t, name)) })
            mouseClick(part(t, "search"))
            t.app.way = way(["a", "x"])
            t.app.end("way", "ok")
            wait(50)
            var list = ["playWay", "saveWay", "changeEnds", "mixSongs"]
            list.forEach(function (name) { inside(part(t, name)) })
            inside(findChild(part(t, "mixSongs").itemAtIndex(0), "takeOut"))
        }

        function test_the_way_is_saved_as_a_playlist_and_says_so() {
            var t = opened()
            found(t)
            mouseClick(part(t, "saveWay"))
            var name = findChild(t.view, "playlistName")
            tryCompare(name, "activeFocus", true)
            keyClick(Qt.Key_Return)
            compare(asked(t.app, "newPlaylist").pop().args, ["Title a → Mira", JSON.stringify(["a", "x", "y", "z"])])
            t.app.end("toPlaylist", "failed", "read only")
            compare(part(t, "mixSaved").text, "read only")
        }

        // Every row shows the cover of its song, of a hit that of what was found.
        function test_the_rows_have_their_covers() {
            var t = opened()
            choose(t, "from", hits([], [], [song("a")]))
            compare(findChild(part(t, "from"), "pickedCover").art, "c-a")
            var field = findChild(part(t, "to"), "endField")
            field.forceActiveFocus()
            keyClick(Qt.Key_M)
            tryVerify(function () { return part(t, "to").request > 0 })
            t.app.found = JSON.stringify(hits([], [{ id: "al", name: "Mira", artist: "Ada", cover: "c-al" }], []))
            t.app.end("find", "ok")
            compare(findChild(part(t, "to"), "hitCover").art, "c-al")
            keyClick(Qt.Key_Return)
            mouseClick(part(t, "search"))
            t.app.way = way(["a", "b"])
            t.app.end("way", "ok")
            wait(50)
            compare(findChild(part(t, "mixSongs").itemAtIndex(1), "wayCover").art, "c-b")
        }

        function tabsThrough(items) {
            items[0].forceActiveFocus()
            for (var i = 1; i < items.length; i++) {
                keyClick(Qt.Key_Tab)
                verify(items[i].activeFocus, "stop " + i + ": " + items[i].objectName)
            }
        }
        function test_tab_walks_from_to_length_and_search() {
            var t = opened()
            var field = function (end) { return findChild(part(t, end), "endField") }
            var lengths = [part(t, "length 10"), part(t, "length 20"), part(t, "length 40")]
            tabsThrough([field("from"), field("to")].concat(lengths))

            // With both chosen: each chosen row and its button, then the lengths and the search.
            ends(t)
            var chosen = function (end) { return [findChild(part(t, end), "picked"), findChild(part(t, end), "clearEnd")] }
            tabsThrough(chosen("from").concat(chosen("to"), lengths, [part(t, "search")]))
        }

        function test_no_way_and_the_same_song_are_told_apart() {
            var t = opened()
            ends(t)
            mouseClick(part(t, "search"))
            t.app.way = way([])
            t.app.end("way", "empty")
            verify(part(t, "mixForm").visible)
            verify(part(t, "mixStatus").text.indexOf(Lang.t("Kein Weg gefunden", "No way found")) === 0)

            mouseClick(part(t, "search"))
            t.app.way = way([], true)
            t.app.end("way", "empty")
            compare(part(t, "mixStatus").text, Lang.t("Beide Enden sind derselbe Song.", "Both ends are the same song."))
        }

        function test_an_answer_for_other_ends_is_dropped() {
            var t = opened()
            ends(t)
            mouseClick(part(t, "search"))
            var old = t.app.lastId
            mouseClick(part(t, "length 40"))
            t.app.way = way(["a", "b"])
            t.app.loaded(old, "way", "ok", "")
            verify(part(t, "mixForm").visible)
            verify(part(t, "search").enabled)
        }

        function habits(muse) {
            var t = opened()
            t.app.muse = muse
            t.app.connection = JSON.stringify({ habitWays: true })
            wait(50)
            return t
        }

        function test_the_way_by_is_offered_only_where_the_server_finds_habits() {
            var t = opened()
            verify(!part(t, "wayBy").visible)

            t = habits(true)
            verify(part(t, "wayBy").visible)
            verify(part(t, "by sound").checked)
            compare(part(t, "by habit").Accessible.name, Lang.t("Weg nach Hörgewohnheit", "Way by listening habits"))
            ends(t)
            part(t, "by habit").forceActiveFocus()
            keyClick(Qt.Key_Space)
            verify(part(t, "by habit").checked)
            mouseClick(part(t, "search"))
            compare(asked(t.app, "way").pop().args, ["song", "a", "artist", "ar", 10, "habit"])

            t.app.way = way([])
            t.app.end("way", "empty")
            verify(part(t, "mixStatus").text.indexOf("AudioMuse") < 0)
            verify(part(t, "mixStatus").text.indexOf(Lang.t("Kein Weg gefunden", "No way found")) === 0)
        }

        function test_without_audiomuse_the_habits_are_the_way() {
            var t = habits(false)
            verify(!part(t, "by sound").enabled)
            verify(part(t, "by habit").checked)
            ends(t)
            mouseClick(part(t, "search"))
            compare(asked(t.app, "way").pop().args[5], "habit")

            var start = createTemporaryObject(startMaker, root, { app: t.app, width: 600, height: 700 })
            verify(findChild(start, "mixRow").visible)
            verify(Commands.commands({ muse: false, habitWays: true }, "en").some(function (c) { return c.id === "mix" }))
        }

        function test_the_way_by_fits_a_phone_width() {
            var t = habits(true)
            t.view.width = 360
            wait(50)
            var names = ["by sound", "by habit", "search"]
            names.forEach(function (name) {
                var item = part(t, name)
                var x = item.mapToItem(t.view, 0, 0).x
                verify(item.width > 0 && x >= 0 && x + item.width <= 360, name + " at " + x + ", " + item.width)
            })
        }

        function test_without_audiomuse_there_is_no_way_in() {
            var app = createTemporaryObject(fakeMaker, root, { muse: false })
            var start = createTemporaryObject(startMaker, root, { app: app, width: 600, height: 700 })
            verify(start, startMaker.errorString())
            verify(!findChild(start, "mixRow").visible)
            var has = function (muse) {
                return Commands.commands({ muse: muse }, "en").some(function (c) { return c.id === "mix" })
            }
            verify(!has(false))
            verify(has(true))
        }

        function test_the_palette_opens_it_and_escape_leads_back() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            wait(50)
            var listed = findChild(page, "palette").commands
            verify(listed.some(function (c) { return c.id === "mix" }), "no entry in the palette")
            Commands.run(page, "mix", "")
            tryVerify(function () { return findChild(page, "mixPage") !== null })
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return findChild(page, "mixPage") === null })
        }
    }
}
