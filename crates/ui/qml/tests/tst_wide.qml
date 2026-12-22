import QtQuick
import QtTest
import "probe.js" as Probe

// The everyday player drawn wide: "Jetzt" stays on its card, the rest opens beside it.
Item {
    id: root
    width: 1100
    height: 760

    QtObject {
        id: fakeWindow
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }, { id: "wetter", de: "Wetter", en: "Weather" }, { id: "satz", de: "Satz", en: "Type" }]
        function openMode(id) {}
    }

    TestCase {
        name: "PlayerWide"
        when: windowShown

        readonly property int nowTab: 0
        readonly property int searchTab: 1
        readonly property int albumsTab: 2
        readonly property int narrow: 460

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        function open(width) {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var page = createTemporaryObject(maker, root, { app: app, window: fakeWindow, width: width || root.width, height: root.height })
            verify(page, maker.errorString())
            wait(50)
            return { app: app, page: page }
        }
        function find(t, name) {
            var item = findChild(t.page, name)
            verify(item, name)
            return item
        }
        function albums(prefix, n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push({ id: prefix + i, name: "Album " + i, artist: "Ada", artistId: "ar", cover: null, songs: [] })
            }
            return out
        }
        function lately(t, n) {
            t.app.lately = JSON.stringify({ heard: albums("h", n), added: albums("a", n) })
            t.app.end("lately", "ok")
            wait(50)
        }

        function test_both_cards_stand_side_by_side() {
            var t = open()
            var now = find(t, "now")
            var rest = find(t, "rest")
            verify(now.visible && rest.visible)
            verify(now.x + now.width <= rest.x)
            verify(!find(t, "tabBar").visible)
            verify(find(t, "words").visible)
            verify(!find(t, "words").activeFocus, "the field takes the keys unasked")
            compare(t.app.count("lately"), 1)
        }

        // Narrow, the start is asked for nothing until its tab is opened.
        function test_drawn_wider_the_second_card_opens() {
            var t = open(narrow)
            verify(!find(t, "rest").visible)
            compare(t.app.count("lately"), 0)
            t.page.width = root.width
            verify(find(t, "rest").visible)
            compare(t.app.count("lately"), 1)
            compare(t.page.tab, nowTab)
            t.page.width = narrow
            verify(find(t, "now").visible)
            verify(!find(t, "rest").visible)
        }

        // The tab and its page stay when the width changes.
        function test_the_open_tab_stays_over_the_widths() {
            var t = open()
            find(t, "sideBar").select(1)
            compare(t.page.tab, albumsTab)
            t.app.albums = JSON.stringify(albums("al", 3))
            t.app.end("albums", "ok")
            t.page.width = narrow
            verify(!find(t, "now").visible)
            compare(find(t, "tabBar").currentIndex, albumsTab)
            compare(find(t, "albums").count, 3)
            compare(t.app.count("albums"), 1)
        }

        function test_the_start_shows_what_was_heard_and_added() {
            var t = open()
            lately(t, 12)
            var heard = find(t, "heard")
            verify(heard.visible && heard.columns > 3, heard.columns)
            mouseClick(findChild(heard, "pick"))
            compare(t.app.count("album"), 1)
            compare(t.app.calls[t.app.calls.length - 1].args[0], "h0")
            verify(find(t, "now").visible)
        }

        // "Später hören" is there only with albums, above the others, and a tap opens the album.
        function test_the_start_shows_the_albums_put_aside() {
            var t = open()
            compare(t.app.count("later"), 1)
            verify(!find(t, "later").visible)
            t.app.later = JSON.stringify(albums("l", 2))
            t.app.end("later", "ok")
            wait(50)
            var later = find(t, "later")
            verify(later.visible)
            verify(later.y < find(t, "heard").y || !find(t, "heard").visible)
            mouseClick(findChild(later, "pick"))
            compare(t.app.calls[t.app.calls.length - 1].args[0], "l0")
            compare(t.app.calls[t.app.calls.length - 1].kind, "album")
        }

        // Often heard albums not heard for long: a row of its own, with when they were last heard.
        function test_the_start_shows_what_was_not_heard_for_long() {
            var t = open()
            verify(!find(t, "unheard").visible, "nothing yet")
            var list = albums("u", 3)
            list[0].lastDays = 250
            list[1].lastDays = 400
            list[2].lastDays = 900
            t.app.unheard = JSON.stringify(list)
            t.app.end("unheard", "ok")
            wait(50)
            var row = find(t, "unheard")
            verify(row.visible)
            var caption = findChild(row, "pick").caption
            verify(/^Ada · (vor 8 Monaten|8 months ago)$/.test(caption), caption)
            mouseClick(findChild(row, "pick"))
            compare(t.app.count("album"), 1)
            compare(t.app.calls[t.app.calls.length - 1].args[0], "u0")

            t.app.unheard = "[]"
            t.app.end("unheard", "empty")
            wait(50)
            verify(!find(t, "unheard").visible)
        }

        // Words typed lead to the hits from anywhere, "Start" leads back from them.
        function test_the_field_searches_from_anywhere() {
            var t = open()
            find(t, "sideBar").select(1)
            find(t, "words").text = "neon"
            compare(t.page.tab, searchTab)
            compare(find(t, "sideBar").currentIndex, -1)
            verify(!find(t, "start").visible)
            tryVerify(function () { return t.app.count("find") === 1 })
            mouseClick(find(t, "sideBar").tabAt(0))
            compare(find(t, "words").text, "")
            compare(find(t, "sideBar").currentIndex, 0)
            verify(find(t, "start").visible)
        }

        // Cleared, the field leaves the section alone.
        function test_an_empty_field_changes_no_section() {
            var t = open()
            find(t, "words").text = "neon"
            find(t, "sideBar").select(1)
            find(t, "words").text = ""
            compare(t.page.tab, albumsTab)
        }

        // What plays is on the other card: the page it was put on from stays.
        function test_playing_leaves_the_page_open() {
            var t = open()
            t.app.begun = JSON.stringify([{ id: 7, kind: "songs", count: 4, named: null,
                                           song: { id: "c", title: "C", artist: "Ada", cover: null }, position: 5 }])
            wait(50)
            mouseClick(find(t, "begun"), 80, 10)
            compare(t.app.count("takeUp"), 1)
            verify(find(t, "start").visible)
        }

        // The start stays in sight while music plays: what was heard lately follows it.
        function test_the_start_follows_what_is_played() {
            var t = open()
            lately(t, 3)
            compare(t.app.count("lately"), 1)
            t.app.status = JSON.stringify({ song: { id: "s", title: "S", artist: "Ada" }, position: 1 })
            tryVerify(function () { return t.app.count("lately") === 2 })
            t.app.end("lately", "ok")
            t.app.status = JSON.stringify({ song: { id: "s", title: "S", artist: "Ada" }, position: 2 })
            wait(find(t, "start").settleMs * 1.5)
            compare(t.app.count("lately"), 2, "the same song")
        }

        // An album opened hides the hits or the start: Return and the section lead back.
        function test_return_and_the_section_lead_back_from_an_album() {
            var t = open()
            lately(t, 3)
            var pages = find(t, "pages")
            mouseClick(findChild(find(t, "heard"), "pick"))
            tryCompare(pages, "busy", false)
            compare(pages.depth, 2)
            mouseClick(find(t, "sideBar").tabAt(0))
            compare(pages.depth, 1)
            compare(find(t, "sideBar").currentIndex, 0)

            find(t, "words").text = "neon"
            tryCompare(pages, "busy", false)
            pages.push(Qt.createComponent(Qt.resolvedUrl("../AlbumView.qml")), { app: t.app, albumId: "x" })
            tryCompare(pages, "busy", false)
            compare(pages.depth, 2)
            find(t, "words").forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(pages.depth, 1)
        }

        function test_the_modes_stand_in_columns() {
            var t = open()
            find(t, "sideBar").select(2)
            var modes = find(t, "modes")
            tryVerify(function () { return modes.itemAtIndex(1) !== null })
            compare(modes.itemAtIndex(0).y, modes.itemAtIndex(1).y)
            verify(modes.itemAtIndex(1).x > 0)
        }

        // As wide as the second card gets, the covers keep near their size.
        function test_more_room_shows_more_albums() {
            var t = open()
            find(t, "sideBar").select(1)
            var grid = find(t, "albums")
            var before = grid.columns
            verify(before > 3, before)
            t.page.width = root.width * 1.5
            tryVerify(function () { return grid.columns > before })
        }
    }
}
