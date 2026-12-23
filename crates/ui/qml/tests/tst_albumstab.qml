import QtQuick
import QtQuick.Window
import QtTest
import "../lang.js" as Lang

// "Alben" with filters that combine: the whole library read once, two sort keys, filters kept.
Item {
    id: root
    width: 460
    height: 760

    // The window keeps the filters, as Main.qml does.
    Component {
        id: keeping
        Window {
            property string uiAlbumFilters: ""
            width: 460
            height: 760
            visible: true
        }
    }

    TestCase {
        name: "AlbumsTab"
        when: windowShown

        readonly property int pageSize: 60
        readonly property int libraryPage: 500
        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../AlbumsTab.qml"))

        function album(i, more) {
            return Object.assign({ id: "al" + i, name: "Album " + i, artist: "Artist " + (i % 3), artistId: "ar",
                                   year: i % 2 ? 2021 : 1999, genre: i % 3 ? "Jazz" : "Soul", plays: i,
                                   lastDays: null, starred: false, rating: 0, cover: null, songs: [] }, more || {})
        }

        function albums(n, from) {
            var out = []
            for (var i = from || 0; i < (from || 0) + n; i++) {
                out.push(album(i))
            }
            return out
        }

        readonly property string kept: JSON.stringify([{ name: "Neu und Jazz",
            picks: [{ kind: "decade", value: 2020 }, { kind: "genre", value: "Jazz" }],
            order: [{ key: "name", desc: false }, { key: "year", desc: false }] }])

        function open(stored) {
            var app = createTemporaryObject(fakeMaker, root)
            var window = createTemporaryObject(keeping, root, { uiAlbumFilters: stored || "" })
            var tab = createTemporaryObject(maker, window.contentItem, { app: app, width: 460, height: 760 })
            verify(tab, maker.errorString())
            window.requestActivate()
            tryCompare(window, "active", true)
            wait(50)
            return { app: app, window: window, tab: tab }
        }

        function find(t, name) {
            var item = findChild(t.tab, name)
            verify(item, name)
            return item
        }

        function answer(t, list) {
            t.app.albums = JSON.stringify(list)
            t.app.end("albums", "ok")
            wait(20)
        }

        // The quick list's first page is in.
        function started(stored) {
            var t = open(stored)
            answer(t, albums(3))
            return t
        }

        function asked(t) {
            var calls = t.app.calls.filter(function (c) { return c.kind === "albums" })
            return calls[calls.length - 1].args.join(",")
        }

        function popup(t) {
            var found = find(t, "filterPopup")
            tryCompare(found, "opened", true)
            return found
        }

        function addFilter(t) {
            mouseClick(find(t, "addFilter"))
            return popup(t)
        }

        function choose(t, section, name) {
            var open = popup(t)
            mouseClick(findChild(open.contentItem, "section:" + section))
            var values = findChild(open.contentItem, "filterValues")
            values.forceLayout()
            for (var i = 0; i < values.count; i++) {
                var row = values.itemAtIndex(i)
                if (row && row.name === name) {
                    mouseClick(row)
                    wait(20)
                    return
                }
            }
            fail("no value " + name)
        }

        function shown(t) {
            var grid = find(t, "albums")
            var out = []
            for (var i = 0; i < grid.count; i++) {
                out.push(grid.model.get(i).album.id)
            }
            return out.join(" ")
        }

        // With the library of `n` albums read and the popup open.
        function withLibrary(n) {
            var t = started()
            addFilter(t)
            answer(t, albums(n))
            return t
        }

        function test_the_whole_library_is_read_in_pages() {
            var t = started()
            compare(asked(t), "newest," + pageSize + ",0")
            addFilter(t)
            compare(asked(t), "name," + libraryPage + ",0")
            answer(t, albums(libraryPage))
            compare(asked(t), "name," + libraryPage + "," + libraryPage)
            compare(find(t, "library").read, libraryPage)
            answer(t, albums(7, libraryPage))
            compare(find(t, "library").albums.albums.length, libraryPage + 7)
            var before = t.app.count("albums")
            keyClick(Qt.Key_Escape)
            addFilter(t)
            compare(t.app.count("albums"), before, "read once")
        }

        function test_filters_combine_and_sort_by_two_keys() {
            var t = withLibrary(6)
            choose(t, "genre", "Jazz")
            compare(find(t, "count").text, Lang.t("4 Alben", "4 albums"))
            verify(!find(t, "order").visible)
            verify(find(t, "sort0").visible)
            // By artist, then year.
            compare(shown(t), "al4 al1 al2 al5")
            choose(t, "decade", Lang.t("2020er", "2020s"))
            compare(shown(t), "al1 al5")
            // OR within a kind.
            choose(t, "genre", "Soul")
            compare(shown(t), "al3 al1 al5")
            keyClick(Qt.Key_Escape)
            find(t, "sort0").select(2)
            compare(shown(t), "al1 al3 al5")
            mouseClick(find(t, "dir0"))
            compare(shown(t), "al5 al3 al1")
        }

        function test_without_a_filter_the_list_is_back() {
            var t = withLibrary(6)
            choose(t, "genre", "Jazz")
            keyClick(Qt.Key_Escape)
            var chip = find(t, "pick:Jazz")
            chip.removeRequested()
            wait(20)
            verify(find(t, "order").visible)
            verify(!findChild(t.tab, "sort0").visible)
            compare(shown(t), "al0 al1 al2")
            find(t, "order").select(1)
            compare(asked(t), "frequent," + pageSize + ",0")
        }

        function test_a_filtered_grid_grows_as_it_is_scrolled() {
            var t = withLibrary(200)
            choose(t, "genre", "Jazz")
            keyClick(Qt.Key_Escape)
            var grid = find(t, "albums")
            var first = grid.count
            verify(first >= pageSize && first < 133, first)
            grid.positionViewAtEnd()
            tryVerify(function () { return grid.count > first })
        }

        function test_the_old_list_stays_dimmed_while_the_library_is_read() {
            var t = started(kept)
            mouseClick(find(t, "kept:Neu und Jazz"))
            compare(asked(t), "name," + libraryPage + ",0")
            var grid = find(t, "albums")
            compare(shown(t), "al0 al1 al2")
            verify(grid.opacity < 1)
            verify(find(t, "readProgress").visible)
            answer(t, albums(libraryPage))
            verify(find(t, "readCount").text.indexOf("500") >= 0, find(t, "readCount").text)
            answer(t, [])
            compare(grid.opacity, 1)
            verify(!find(t, "readProgress").visible)
            compare(find(t, "sort0").currentIndex, 2)
            verify(find(t, "pick:Jazz").visible)
        }

        function test_a_failed_read_is_asked_again() {
            var t = started(kept)
            mouseClick(find(t, "kept:Neu und Jazz"))
            t.app.end("albums", "failed", "server gone")
            wait(20)
            verify(find(t, "library").visible)
            compare(find(t, "library").reason, "server gone")
            var before = t.app.count("albums")
            mouseClick(find(t, "again"))
            compare(t.app.count("albums"), before + 1)
            answer(t, albums(6))
            verify(!find(t, "library").visible)
        }

        function test_a_filter_is_kept_and_removed() {
            var t = withLibrary(6)
            choose(t, "genre", "Jazz")
            keyClick(Qt.Key_Escape)
            // Gone: it lies over the button while it fades.
            tryCompare(find(t, "filterPopup"), "visible", false)
            mouseClick(find(t, "keepFilter"))
            var naming = find(t, "filterNaming")
            tryCompare(naming, "opened", true)
            keyClick(Qt.Key_Return)
            var stored = JSON.parse(t.window.uiAlbumFilters)
            compare(stored.length, 1)
            compare(stored[0].name, "Jazz")
            compare(stored[0].picks, [{ kind: "genre", value: "Jazz" }])
            tryCompare(naming, "visible", false)
            var chip = find(t, "kept:Jazz")
            verify(chip.checked)
            chip.removeRequested()
            compare(JSON.parse(t.window.uiAlbumFilters), [])
        }

        function test_broken_kept_filters_are_none() {
            var t = started("{nope")
            compare(findChild(t.tab, "kept:Neu und Jazz"), null)
            verify(!find(t, "keptFilters").visible)
        }

        function test_an_old_library_is_read_again_when_the_tab_is_shown() {
            var t = withLibrary(6)
            choose(t, "genre", "Jazz")
            keyClick(Qt.Key_Escape)
            var before = t.app.count("albums")
            t.tab.visible = false
            t.tab.visible = true
            compare(t.app.count("albums"), before, "still fresh")
            find(t, "library").staleMs = -1
            t.tab.visible = false
            t.tab.visible = true
            compare(t.app.count("albums"), before + 1)
            compare(shown(t), "al4 al1 al2 al5", "the old one stays until then")
            answer(t, albums(2, 1))
            compare(shown(t), "al1 al2")
        }

        function test_another_server_reads_anew() {
            var t = withLibrary(6)
            choose(t, "genre", "Jazz")
            keyClick(Qt.Key_Escape)
            t.app.connection = JSON.stringify({ navidrome: { state: "checking" } })
            compare(find(t, "library").albums, null)
            var before = t.app.count("albums")
            t.app.connection = JSON.stringify({ navidrome: { state: "ok" } })
            compare(t.app.count("albums"), before + 1)
            answer(t, albums(2, 1))
            compare(shown(t), "al1 al2")
        }

        // Both ask `albums`, and only the last one asked is answered.
        function test_the_list_left_unread_is_asked_again() {
            var t = open()
            addFilter(t)
            compare(asked(t), "name," + libraryPage + ",0")
            keyClick(Qt.Key_Escape)
            tryCompare(find(t, "filterPopup"), "visible", false)
            compare(asked(t), "newest," + pageSize + ",0")
            answer(t, albums(3))
            compare(shown(t), "al0 al1 al2")
        }

        // The library's read took the quick list's answer; the filter is gone again, the popup shut.
        function test_the_list_left_unread_comes_after_the_last_chip() {
            var t = open(kept)
            mouseClick(find(t, "kept:Neu und Jazz"))
            answer(t, albums(6))
            find(t, "pick:Jazz").removeRequested()
            find(t, "pick:" + Lang.t("2020er", "2020s")).removeRequested()
            compare(asked(t), "newest," + pageSize + ",0")
            answer(t, albums(3))
            compare(shown(t), "al0 al1 al2")
        }

        // Shown again the list asks anew; cut off, it begins at its first album again.
        function test_a_refresh_left_unread_begins_at_the_first() {
            var t = open()
            find(t, "order").select(1)
            answer(t, albums(pageSize))
            t.tab.visible = false
            t.tab.visible = true
            compare(asked(t), "frequent," + pageSize + ",0")
            addFilter(t)
            keyClick(Qt.Key_Escape)
            tryCompare(find(t, "filterPopup"), "visible", false)
            compare(asked(t), "frequent," + pageSize + ",0")
            answer(t, albums(3))
            compare(shown(t), "al0 al1 al2")
        }

        function test_the_popup_is_used_with_the_keys() {
            var t = withLibrary(6)
            var open = popup(t)
            mouseClick(findChild(open.contentItem, "section:genre"))
            var search = findChild(open.contentItem, "filterSearch")
            search.forceActiveFocus()
            keyClick(Qt.Key_S)
            keyClick(Qt.Key_O)
            var values = findChild(open.contentItem, "filterValues")
            compare(values.count, 1)
            keyClick(Qt.Key_Down)
            verify(values.activeFocus)
            keyClick(Qt.Key_Space)
            compare(find(t, "count").text, Lang.t("2 Alben", "2 albums"))
            keyClick(Qt.Key_Return)
            verify(find(t, "order").visible, "picked off again")
            keyClick(Qt.Key_Escape)
            tryCompare(open, "visible", false)
        }

        // A pick can add a line of chips: the popup must not lie over them.
        function test_the_popup_stays_under_the_chips() {
            var t = withLibrary(6)
            var open = popup(t)
            var header = open.parent
            var before = header.height
            choose(t, "genre", "Jazz")
            tryVerify(function () { return header.height > before })
            verify(open.y >= header.height, open.y + " " + header.height)
        }

        function test_a_narrow_popup_takes_the_width() {
            var t = withLibrary(6)
            var open = popup(t)
            verify(open.width >= 400, open.width)
            keyClick(Qt.Key_Escape)
            t.window.width = 1100
            t.tab.width = 1100
            open = addFilter(t)
            verify(open.width < 500, open.width)
        }
    }
}
