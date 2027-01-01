import QtQuick
import QtTest
import "data.js" as Data

// Every scrolling view of the app scrolls as KDE's programs do: a notch is the system's lines,
// the mouse does not drag, the ends are reached exactly, a turn back answers at once.
Item {
    id: root
    width: 1100
    height: 760

    // One notch, as Kirigami counts it: 20 px for each of the system's lines.
    readonly property real notch: 20 * Qt.styleHints.wheelScrollLines
    // Longer than Kirigami's and Kante's scroll animations.
    readonly property int settleMs: 600

    TestCase {
        id: test
        name: "Wheel"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))

        function make(file, props) {
            var maker = Qt.createComponent(Qt.resolvedUrl("../" + file + ".qml"))
            var item = createTemporaryObject(maker, root, props)
            verify(item, maker.errorString())
            return item
        }
        function app(props) {
            var app = createTemporaryObject(fakeMaker, root, props || {})
            verify(app, fakeMaker.errorString())
            return app
        }
        QtObject {
            id: win
            function arg(name, fallback) { return fallback }
            function closeSettings() {}
        }
        function mode(name, fake, width, height) {
            return make("modes/" + name, { app: fake, window: win, width: width || 800, height: height || 600 })
        }

        function songs(n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push({ id: "s" + i, title: "Title " + i, artist: "Ada", album: "Album", albumId: "al",
                           duration: 100, cover: null, track: i + 1, plays: 1, energy: 0.5, valence: 0.5 })
            }
            return out
        }
        function albums(n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push({ id: "a" + i, name: "Album " + i, artist: "Ada", year: 1990 + i % 30, cover: null,
                           genre: "Genre " + i, lastDays: 100, duration: 600, plays: 3, reason: "often", songs: [] })
            }
            return out
        }

        // Every Flickable below `item`, itself included.
        function flickables(item, into) {
            var found = into || []
            if (!item) {
                return found
            }
            if (item.contentY !== undefined && item.contentHeight !== undefined && item.flickDeceleration !== undefined) {
                found.push(item)
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                flickables(kids[i], found)
            }
            return found
        }
        function tall(f) { return f.visible && f.contentHeight + f.topMargin + f.bottomMargin > f.height + 3 * root.notch }
        function broad(f) { return f.visible && f.contentWidth > f.width + 3 * root.notch && f.width > 0 }
        // The first view below `item` that has more than it shows.
        function scroller(item, fits) {
            var found = null
            tryVerify(function () {
                found = flickables(item).find(fits || tall) || null
                return found !== null
            }, 3000, "nothing to scroll")
            waitForRendering(found)
            wait(100)
            return found
        }

        function first(f) { return f.originY - f.topMargin }
        function last(f) { return Math.max(first(f), f.originY + f.contentHeight + f.bottomMargin - f.height) }
        function turn(f, by, modifiers) {
            mouseWheel(f, f.width / 2, f.height / 2, 0, by, Qt.NoButton, modifiers || Qt.NoModifier)
        }
        function arrive(f, y, what) {
            tryVerify(function () { return Math.abs(f.contentY - y) <= 1 }, 2000,
                      what + ": " + f.contentY + " instead of " + y)
        }

        function scrolls(f) {
            f.contentY = first(f)
            wait(50)
            var start = f.contentY

            turn(f, -120)
            arrive(f, start + root.notch, "a notch")
            turn(f, -120)
            turn(f, -120)
            arrive(f, start + 3 * root.notch, "notches add up")
            turn(f, -120)
            wait(30)
            turn(f, 120)
            arrive(f, start + 3 * root.notch, "turned back")

            // Upwards with the left button: a phone would scroll on.
            var x = f.width / 2
            mouseDrag(f, x, f.height - 5, 0, -(f.height - 10))
            wait(root.settleMs)
            compare(Math.round(f.contentY), Math.round(start + 3 * root.notch), "a mouse drag scrolled")

            var notches = Math.ceil((last(f) - f.contentY) / root.notch) + 3
            for (var i = 0; i < notches; i++) {
                turn(f, -120)
            }
            wait(root.settleMs)
            arrive(f, last(f), "the end")
            compare(f.boundsBehavior, Flickable.StopAtBounds)
        }

        // ---- the player ----------------------------------------------------------------

        function test_album_grid() {
            var view = make("AlbumGrid", { app: app(), albums: albums(60), width: 500, height: 400 })
            scrolls(scroller(view))
        }

        function test_playlist() {
            var fake = app()
            var view = make("PlaylistView", { app: fake, playlistId: "p", width: 600, height: 400 })
            fake.playlist = JSON.stringify({ id: "p", name: "P", songs: songs(60) })
            fake.end("playlist", "ok")
            scrolls(scroller(view))
        }

        function test_search_hits() {
            var fake = app()
            var view = make("SearchTab", { app: fake, width: 600, height: 400 })
            view.words = "title"
            tryVerify(function () { return fake.pending.find !== undefined })
            fake.found = JSON.stringify({ songs: songs(40), albums: [], artists: [] })
            fake.end("find", "ok")
            var hits = null
            tryVerify(function () { hits = findChild(view, "hits"); return hits !== null })
            scrolls(scroller(hits))
        }

        function startView(height) {
            var begun = songs(20).map(function (song, i) {
                return { id: "b" + i, kind: "album", name: "Album " + i, position: 10, song: song }
            })
            var fake = app({ begun: JSON.stringify(begun) })
            var view = make("StartView", { app: fake, width: 500, height: height })
            fake.picks = JSON.stringify(albums(3))
            fake.end("picks", "ok")
            return view
        }
        function test_start() {
            scrolls(scroller(startView(400)))
        }

        // A strip of albums in the page is no view of its own: the wheel over it scrolls the page.
        function test_the_wheel_over_a_strip_scrolls_the_page() {
            var view = startView(400)
            var strip = findChild(view, "today")
            var tile = null
            tryVerify(function () { tile = findChild(strip, "pick"); return tile !== null && tile.width > 0 })
            var page = scroller(view)
            page.contentY = Math.max(first(page), Math.min(last(page) - root.notch, tile.mapToItem(page.contentItem, 0, 0).y))
            wait(50)
            var before = page.contentY
            mouseWheel(tile, tile.width / 2, tile.height / 2, 0, -120)
            arrive(page, before + root.notch, "over the strip")
        }

        // The pointer of the test before must not rest on a view made anew.
        function init() {
            mouseMove(root, root.width - 1, root.height - 1)
        }

        function test_album() {
            var fake = app()
            var view = make("AlbumView", { app: fake, albumId: "al", width: 600, height: 400 })
            fake.shelf = JSON.stringify([{ id: "al", name: "N", artist: "Ada", songs: songs(60) }])
            fake.end("album", "ok")
            scrolls(scroller(view))
        }

        function test_artist() {
            var fake = app()
            var view = make("ArtistView", { app: fake, artistId: "ar", width: 500, height: 500 })
            fake.artist = JSON.stringify({ id: "ar", name: "Ada", albums: albums(60) })
            fake.end("artist", "ok")
            scrolls(scroller(view))
        }

        function test_decade() {
            var fake = app()
            var view = make("DecadeView", { app: fake, from: 1990, width: 500, height: 500 })
            fake.albums = JSON.stringify(albums(60))
            fake.end("albums", "ok")
            scrolls(scroller(view))
        }

        function test_look_back() {
            var fake = app()
            var view = make("LookBack", { app: fake, width: 500, height: 400 })
            var now = Math.floor(Date.now() / 1000)
            var named = albums(5).map(function (a) { return { id: a.id, name: a.name, artist: a.artist, seconds: 100, plays: 2 } })
            fake.heard = JSON.stringify({ first: now - 100000, before: null, songCount: 10,
                songs: songs(10).map(function (s) { return Object.assign(s, { plays: 2, seconds: 100 }) }),
                artists: named, albums: named, hours: [{ at: now - 7200, seconds: 3600 }] })
            fake.end("heard", "ok")
            scrolls(scroller(view))
        }

        function test_booklet() {
            var song = Object.assign(songs(1)[0], { artists: [{ id: "a", name: "Ada" }], year: 1999, genre: "Jazz",
                contributors: songs(30).map(function (s, i) { return { role: "producer " + i, id: "c" + i, name: "C " + i } }) })
            var view = make("Booklet", { app: app(), song: song, width: 500, height: 300 })
            scrolls(scroller(view))
        }

        function test_modes_tab() {
            var modes = songs(60).map(function (s) { return { id: s.id, de: s.title, en: s.title } })
            var view = make("ModesTab", { modes: modes, width: 300, height: 400 })
            scrolls(scroller(view))
        }

        function test_filter_values() {
            var values = albums(60).map(function (a) { return { value: a.genre, count: 1 } })
            var library = { albums: { has: { genre: true } }, running: false, read: 0, reason: "" }
            var popup = make("AlbumFilterPopup", { library: library, facets: { genre: values }, section: "genre", width: 300 })
            popup.open()
            tryCompare(popup, "opened", true)
            scrolls(scroller(popup.contentItem))
        }

        function nowTab(height) {
            var entries = songs(60).map(function (song, i) { return { key: i + 1, broken: false, song: song } })
            var fake = app({
                status: JSON.stringify({ song: entries[0].song, position: 5, length: 100, paused: false }),
                queue: JSON.stringify({ playing: 1, waits: null, entries: entries }),
                settings: JSON.stringify({ output: { volume: 0.5 } })
            })
            var page = make("NowTab", { app: fake, width: 420, height: height })
            return { app: fake, page: page, list: scroller(findChild(page, "coming")) }
        }
        function test_now() {
            scrolls(nowTab(500).list)
        }

        // Brings `item` to the middle of the view and turns the wheel on it.
        function scrollsOver(f, item) {
            var y = item.mapToItem(f.contentItem, 0, 0).y - f.height / 2
            f.contentY = Math.max(first(f) + root.notch, Math.min(last(f) - root.notch, y))
            wait(50)
            var before = f.contentY
            mouseWheel(item, item.width / 2, item.height / 2, 0, -120)
            arrive(f, before + root.notch, "over " + item.objectName)
            // The tail of the animation, which would take the next place set.
            wait(root.settleMs)
        }

        function test_now_over_the_seek_slider() {
            var t = nowTab(500)
            scrollsOver(t.list, findChild(t.page, "seek"))
            compare(t.app.count("seek"), 0)
        }

        // A volume that came under the pointer with the list: the wheel stays with the list.
        function test_now_over_the_volume_while_scrolling() {
            var t = nowTab(500)
            var row = findChild(t.page, "volumeRow")
            t.list.contentY = row.mapToItem(t.list.contentItem, 0, 0).y - 100
            wait(50)
            var before = t.list.contentY
            mouseWheel(row, row.width / 2, row.height / 2, 0, -120)
            arrive(t.list, before + root.notch, "over the volume")
            compare(t.app.count("setSetting"), 0)
        }

        function test_lyrics() {
            var fake = app()
            var view = make("LyricsView", { app: fake, songId: "s", width: 400, height: 400 })
            fake.lyrics = JSON.stringify({ id: "s", lines: songs(80).map(function (s) { return { text: s.title, at: null } }) })
            fake.end("lyrics", "ok")
            scrolls(scroller(view))
        }

        // ---- settings and albums -------------------------------------------------------

        function settingsPage() {
            var fake = app()
            var page = make("SettingsPage", { app: fake, window: win, width: 500, height: 400 })
            return { app: fake, page: page }
        }
        function test_settings() {
            scrolls(scroller(settingsPage().page))
        }
        function test_settings_over_a_slider() {
            var t = settingsPage()
            var f = scroller(t.page)
            var sliders = []
            function collect(item) {
                if (item.from !== undefined && item.stepSize !== undefined && item.moved !== undefined) {
                    sliders.push(item)
                }
                for (var i = 0; i < item.children.length; i++) {
                    collect(item.children[i])
                }
            }
            collect(f.contentItem)
            verify(sliders.length >= 5, sliders.length)
            for (var i = 0; i < sliders.length; i++) {
                scrollsOver(f, sliders[i])
            }
            compare(t.app.count("setSetting"), 0)
        }

        // The drop-downs and number fields under `item`, which the desktop's style would turn
        // by the wheel.
        function choosers(item, found) {
            found = found || []
            var combo = item.popup !== undefined && item.currentIndex !== undefined && item.textRole !== undefined
            var spin = item.stepSize !== undefined && item.textFromValue !== undefined
            if ((combo || spin) && item.visible && item.enabled) {
                found.push(item)
                return found
            }
            for (var i = 0; i < item.children.length; i++) {
                choosers(item.children[i], found)
            }
            return found
        }
        function chosen(item) { return item.textRole !== undefined ? item.currentIndex : item.value }
        // The wheel over each of them scrolls `f` and chooses nothing.
        function scrollsOverChoosers(f, at_least) {
            var found = []
            tryVerify(function () {
                found = choosers(f.contentItem)
                return found.length >= at_least
            }, 3000, "too few: " + found.length)
            for (var i = 0; i < found.length; i++) {
                var before = chosen(found[i])
                scrollsOver(f, found[i])
                compare(chosen(found[i]), before, found[i].objectName + " " + i)
            }
        }

        // The narrow settings window: the output device and the equalizer's fields.
        function test_settings_over_a_drop_down() {
            var fake = app({ settings: JSON.stringify({ dsp: { eq: { enabled: true, bands: [
                { kind: "peak", hz: 1000, "gain-db": 0, q: 1 }] } } }) })
            var page = make("SettingsPage", { app: fake, window: win, width: 360, height: 400 })
            tryVerify(function () { return fake.pending.outputs !== undefined })
            fake.outputs = JSON.stringify([{ id: "alsa:pipewire", name: "PipeWire", isDefault: false },
                                           { id: "alsa:hdmi", name: "HDMI", isDefault: false }])
            fake.end("outputs", "ok")
            var f = scroller(page)
            scrollsOverChoosers(f, 2)
            compare(fake.count("setSetting"), 0)
            compare(fake.count("reopenOutput"), 0)
        }

        function test_playlist_rules_over_a_drop_down() {
            var fake = app()
            var view = make("PlaylistRules", { app: fake, playlistId: "p1", width: 360, height: 300 })
            fake.genres = JSON.stringify([{ name: "Jazz", albums: 2 }, { name: "Soul", albums: 1 }])
            fake.end("genres", "ok")
            fake.rules = JSON.stringify({ id: "p1", name: "Old", editable: true, bpm: false, rules: {
                match: "any", sort: "year", order: "asc", limit: 50,
                conditions: [{ field: "genre", op: "is", value: "Jazz" },
                             { field: "year", op: "range", value: 1990, to: 1999 }] } })
            fake.end("rules", "ok")
            scrollsOverChoosers(scroller(view), 6)
        }

        // The sort box above the albums is a drop-down: the wheel on it scrolls the albums.
        function test_albums_over_a_drop_down() {
            var fake = app()
            var tab = make("AlbumsTab", { app: fake, width: 600, height: 500 })
            tryVerify(function () { return fake.pending.albums !== undefined })
            fake.albums = JSON.stringify(albums(60))
            fake.end("albums", "ok")
            var grid = scroller(tab)
            var box = findChild(tab, "order")
            var sort = box.currentIndex
            mouseWheel(box, box.width / 2, box.height / 2, 0, -120)
            arrive(grid, first(grid) + root.notch, "over the drop-down")
            compare(box.currentIndex, sort)
        }

        // ---- the modes -----------------------------------------------------------------

        // A short page: one notch is enough to tell.
        function test_satz() {
            var page = mode("Satz", app(), 240, 130)
            var f = scroller(page, function (f) { return f.visible && f.contentHeight > f.height + root.notch })
            turn(f, -120)
            arrive(f, first(f) + root.notch, "a notch")
        }

        function test_die_eine() {
            var fake = app()
            var page = mode("DieEine", fake, 500, 300)
            var one = albums(1)[0]
            one.songs = songs(12)
            fake.shelf = JSON.stringify([one])
            fake.end("shelf", "ok", "")
            scrolls(scroller(page))
        }

        function test_bohrkern() {
            var fake = app()
            var page = mode("Bohrkern", fake, 800, 400)
            var rows = songs(30).map(function (s, i) {
                return { year: 2025 - i, albumId: "a" + i, album: "A" + i, artist: "X", hours: 3,
                         state: "ok", reason: "", songs: [], trackIds: [] }
            })
            fake.history = JSON.stringify({ by: "navidrome", unread: 0, rows: rows })
            fake.end("history", "ok", "")
            scrolls(scroller(page))
        }

        function test_garten() {
            var fake = app()
            var page = mode("Garten", fake, 600, 500)
            var shelf = albums(40)
            shelf.forEach(function (a) { a.lastPlayed = "2026-11-01"; a.songs = songs(1) })
            fake.shelf = JSON.stringify(shelf)
            fake.end("shelf", "ok", "")
            scrolls(scroller(page))
        }

        function block(width) {
            var fake = app()
            var page = mode("Block", fake, width, 500)
            var all = albums(60)
            fake.albums = JSON.stringify(all)
            fake.end("albums", "ok", "")
            return { app: fake, page: page }
        }
        function test_block() {
            var f = scroller(block(1100).page)
            scrolls(f)
        }

        function linie(width, height) {
            var entries = songs(30).map(function (s, i) { return { key: i + 1, broken: false, next: false, song: s } })
            var fake = app({ queue: JSON.stringify({ playing: 1, waits: null, entries: entries }),
                             status: JSON.stringify({ song: entries[0].song, position: 5, length: 100, paused: true }) })
            return mode("Linie", fake, width, height)
        }
        function test_linie_rows() {
            scrolls(scroller(linie(500, 500)))
        }

        function test_deck() {
            var fake = app()
            var page = mode("Deck", fake, 800, 500)
            for (var i = 0; i < 80; i++) {
                page.say("dim", "line " + i)
            }
            var f = scroller(page)
            tryCompare(f, "moving", false)
            scrolls(f)
        }

        // ---- the strips that go sideways -----------------------------------------------

        function sideways(f) {
            var before = f.contentX
            var x = before + f.width / 2 > f.contentWidth - f.width ? -1 : 1
            mouseDrag(f, x > 0 ? f.width - 5 : 5, f.height / 2, -x * (f.width - 10), 0)
            wait(root.settleMs)
            compare(Math.round(f.contentX), Math.round(before), "a mouse drag scrolled")
            compare(f.boundsBehavior, Flickable.StopAtBounds)
        }

        // A mouse wheel turns one way only: over a row it goes sideways, to the ends and no further.
        function turnsSideways(f) {
            f.contentX = f.originX
            wait(50)
            turn(f, -120)
            tryVerify(function () { return f.contentX > f.originX + 1 }, 2000, "the wheel did not turn the row")
            wait(root.settleMs)
            fuzzyCompare(f.contentX - f.originX, Math.min(root.notch, f.contentWidth - f.width), 1, "one notch sideways")
            turn(f, 120 * 1000)
            tryVerify(function () { return Math.abs(f.contentX - f.originX) <= 1 }, 2000, "past the start: " + f.contentX)
            turn(f, -120 * 1000)
            var end = f.originX + f.contentWidth - f.width
            tryVerify(function () { return Math.abs(f.contentX - end) <= 1 }, 2000, "past the end: " + f.contentX)
            f.contentX = f.originX
            wait(root.settleMs)
        }

        // The first thing in the row the keys reach that lies wholly or partly past its right edge.
        function beyond(f) {
            var found = null
            function search(item) {
                for (var i = 0; i < item.children.length && !found; i++) {
                    var kid = item.children[i]
                    if (!kid.activeFocusOnTab) {
                        search(kid)
                    } else if (kid.visible && kid.mapToItem(f, 0, 0).x + kid.width > f.width + 1) {
                        found = kid
                    }
                }
            }
            search(f.contentItem)
            verify(found, "nothing past the edge")
            return found
        }
        function inSight(f, item) {
            var x = item.mapToItem(f, 0, 0).x
            return x >= -1 && x + item.width <= f.width + 1
        }
        function revealsByKey(f) {
            f.contentX = f.originX
            wait(50)
            var item = beyond(f)
            // Only a control knows how it got the focus; the other rows take none by mouse.
            if (item.focusReason !== undefined) {
                item.forceActiveFocus(Qt.MouseFocusReason)
                wait(50)
                compare(f.contentX, f.originX, "focus by mouse moved the row")
                item.focus = false
                root.forceActiveFocus()
            }
            var next = nextPast(f, item)
            next.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(function () { return inSight(f, next) }, 2000, "focus by key out of sight: " + f.contentX)
            var at = f.contentX
            f.contentX = f.originX
            away(f)
            compare(next.activeFocus, true)
            compare(f.contentX, f.originX, "coming back to the window moved the row from " + at)
        }
        // Another thing past the edge than `item`.
        function nextPast(f, item) {
            var next = item.nextItemInFocusChain(true)
            while (next && next !== item && inSight(f, next)) {
                next = next.nextItemInFocusChain(true)
            }
            verify(next && next !== item, "no second item past the edge")
            return next
        }

        Component {
            id: otherWindow
            Window { width: 50; height: 50; visible: true }
        }
        // Another window takes the focus and gives it back.
        function away(item, meanwhile) {
            var home = item.Window.window
            var other = createTemporaryObject(otherWindow, root)
            other.requestActivate()
            tryVerify(function () { return home.activeFocusItem === null }, 2000, "the window stayed active")
            if (meanwhile) {
                meanwhile()
            }
            other.close()
            home.requestActivate()
            tryVerify(function () { return home.activeFocusItem !== null }, 2000, "the window did not come back")
            wait(50)
        }

        // Back in the window with the focus on the same row, the list stays where it was scrolled
        // to; Tab to another row still brings that into sight, also after having been away.
        function test_back_in_the_window() {
            var modes = songs(60).map(function (s) { return { id: s.id, de: s.title, en: s.title } })
            var view = make("ModesTab", { modes: modes, width: 300, height: 400 })
            var f = scroller(view)
            var rows = []
            function search(item) {
                for (var i = 0; i < item.children.length; i++) {
                    var kid = item.children[i]
                    if (kid.activeFocusOnTab && kid.visible) {
                        rows.push(kid)
                    }
                    search(kid)
                }
            }
            search(f.contentItem)
            verify(rows.length > 1, rows.length)
            rows.sort(function (a, b) { return a.y - b.y })
            var one = rows[0]
            var two = rows[1]
            // Both rows just above the view, near enough that the list keeps them.
            var past = two.y + two.height + root.notch
            f.contentY = first(f)
            one.forceActiveFocus(Qt.TabFocusReason)
            wait(50)
            f.contentY = past
            wait(root.settleMs)
            away(f)
            compare(one.activeFocus, true)
            compare(Math.round(f.contentY), Math.round(past), "coming back moved the list")

            two.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(function () { return f.contentY <= two.y }, 2000, "Tab did not reveal")
            f.contentY = past
            wait(root.settleMs)
            away(f, function () { one.forceActiveFocus(Qt.TabFocusReason) })
            tryVerify(function () { return f.contentY <= one.y }, 2000, "another row was not revealed")
        }

        function test_kept_filters() {
            var kept = songs(30).map(function (s) { return { name: s.title, picks: [], order: [] } })
            var view = make("KeptFilters", { filters: kept, order: [{ key: "name", desc: false }], width: 300 })
            var f = scroller(view, broad)
            sideways(f)
            turnsSideways(f)
            revealsByKey(f)
        }

        function test_linie_map() {
            var f = scroller(linie(900, 600), broad)
            sideways(f)
            turnsSideways(f)
        }

        function test_platform() {
            var begun = songs(12).map(function (song, i) {
                return { id: "b" + i, kind: "album", name: "Album " + i, position: 10, song: song }
            })
            var fake = app({ begun: JSON.stringify(begun) })
            var page = mode("Linie", fake, 800, 600)
            var platform = null
            tryVerify(function () { platform = findChild(page, "platform"); return platform !== null && platform.visible })
            var f = scroller(platform, broad)
            sideways(f)
            turnsSideways(f)
            revealsByKey(f)
        }

        function test_woodpile() {
            var fake = app()
            var page = mode("Feuer", fake, 700, 600)
            var shelf = albums(30)
            shelf.forEach(function (a) { a.songs = songs(2) })
            fake.shelf = JSON.stringify(shelf)
            fake.end("shelf", "ok", "")
            var f = scroller(page, broad)
            sideways(f)
            turnsSideways(f)
            revealsByKey(f)
        }
    }
}
