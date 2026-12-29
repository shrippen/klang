import QtQuick
import QtTest
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import ".."
import "../lang.js" as Lang
import "probe.js" as Probe

// The everyday player's tabs against the fake app: switching, the albums with their pages, the
// modes.
Item {
    id: root
    width: 460
    height: 800

    QtObject {
        id: fakeWindow
        property string opened
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }, { id: "wetter", de: "Wetter", en: "Weather" }]
        property int settingsOpened: 0
        function openMode(id) { opened = id }
        function openSettings() { settingsOpened++ }
    }

    // The real window's page stack: the settings lie over the player there.
    Component {
        id: windowMaker
        Kirigami.ApplicationWindow {
            width: 460
            height: 800
            visible: true
            id: stackWindow
            property var modes: []
            PageRowKeys { row: stackWindow.pageStack }
            Component.onCompleted: pageStack.columnView.columnResizeMode = Kirigami.ColumnView.SingleColumn
        }
    }
    Component {
        id: overMaker
        Kirigami.Page {}
    }

    TestCase {
        name: "PlayerPage"
        when: windowShown

        readonly property int searchTab: 1
        readonly property int albumsTab: 2
        readonly property int stationsTab: 3
        readonly property int modesTab: 4
        readonly property int pageSize: 60

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        function picture(colour) {
            return "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'>"
                + "<rect width='20' height='20' fill='" + colour + "'/></svg>"
        }
        function withCover(id) {
            return JSON.stringify({ song: { id: id, title: id, artist: "Ada", duration: 9, cover: "al-" + id }, position: 1 })
        }
        function test_the_card_keeps_its_colour_until_the_next_is_known() {
            var t = open({ status: withCover("a") })
            var asked = t.app.calls.filter(function (c) { return c.kind === "cover" && c.args[0] === "al-a" })
            asked.forEach(function (c) { t.app.coverReady("al-a", c.args[1], picture("teal")) })
            tryCompare(t.page, "coloured", true)
            t.app.status = withCover("b")
            wait(100)
            compare(t.page.coloured, true, "while b's loads")
            asked.forEach(function (c) { t.app.coverReady("al-b", c.args[1], "") })
            compare(t.page.coloured, false, "b has none that loads")
        }
        // A cover that failed before is not told again.
        function test_no_cover_told_the_colour_goes() {
            var t = open({ status: withCover("a") })
            t.app.calls.filter(function (c) { return c.kind === "cover" }).forEach(function (c) {
                t.app.coverReady("al-a", c.args[1], picture("olive"))
            })
            tryCompare(t.page, "coloured", true)
            t.page.colourWaitMs = 100
            t.app.status = withCover("b")
            tryCompare(t.page, "coloured", false)
        }

        function open(props) {
            var app = createTemporaryObject(fakeMaker, root, props || { status: JSON.stringify({ song: null }) })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, maker.errorString())
            wait(50)
            return { app: app, page: page }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function last(app) {
            var call = app.calls.filter(function (c) { return c.kind !== "cover" }).pop()
            return call.kind + " " + call.args.join(",")
        }

        function albumsFrom(from, n) {
            var out = []
            for (var i = from; i < from + n; i++) {
                out.push({ id: "al" + i, name: "Album " + i, artist: "Ada", artistId: "ar", year: null, cover: null, songs: [] })
            }
            return out
        }

        function song(id, disc, track) {
            return { id: id, title: "Title " + id, artist: "Ada", album: "Neon", duration: 100, disc: disc, track: track }
        }

        // "Alben" with its first page of `n` albums.
        function openAlbums(n) {
            var t = open()
            mouseClick(find(t.page, "tabBar").tabAt(albumsTab))
            compare(last(t.app), "albums newest," + pageSize + ",0")
            t.app.albums = JSON.stringify(albumsFrom(0, n))
            t.app.end("albums", "ok")
            t.grid = find(t.page, "albums")
            tryVerify(function () { return t.grid.itemAtIndex(0) !== null })
            wait(50)
            return t
        }

        // The page of album "al0", two songs on disc 1 and one on disc 2.
        function openAlbum() {
            var t = openAlbums(3)
            mouseClick(find(t.grid.itemAtIndex(0), "album"))
            compare(last(t.app), "album al0")
            t.app.shelf = JSON.stringify([{ id: "al0", name: "Neon", artist: "Ada", artistId: "ar", year: 2019, genre: "Jazz", cover: null,
                                            songs: [song("a", 1, 1), song("b", 1, 2), song("c", 2, 1)] }])
            t.app.end("album", "ok")
            t.songs = find(t.page, "songs")
            tryCompare(find(t.page, "pages"), "busy", false)
            wait(50)
            return t
        }

        // Back from a mode: the player ends its scene, whether its voices sing or still load.
        function test_opening_goes_back_to_the_queue() {
            var t = open()
            compare(t.app.count("toQueue"), 1)
            compare(last(t.app), "toQueue 1.5")
        }

        function test_a_closed_message_does_not_hide_the_next() {
            var t = open({ trouble: "one" })
            var message = find(t.page, "trouble")
            verify(message.visible)
            // What its close button does.
            message.visible = false
            t.app.trouble = "two"
            verify(message.visible)
            t.app.trouble = ""
            verify(!message.visible)
        }

        function test_a_closed_message_comes_back_with_the_same_words() {
            var t = open({ trouble: "one" })
            var message = find(t.page, "trouble")
            // A page hidden and shown again keeps it: nobody closed it.
            t.page.visible = false
            t.page.visible = true
            compare(t.app.trouble, "one")
            verify(message.visible)
            message.visible = false
            // `KlangApp` says so of the same words told again.
            t.app.troubleChanged()
            verify(message.visible)
        }

        // Nothing is asked of the server for a tab nobody opened.
        function test_a_tab_is_built_when_it_is_opened() {
            var t = open()
            compare(t.app.count("albums"), 0)
            t.page.tab = albumsTab
            compare(t.app.count("albums"), 1)
            t.page.tab = 0
            t.page.tab = albumsTab
            compare(t.app.count("albums"), 1)
        }

        function test_the_order_is_chosen() {
            var t = openAlbums(3)
            t.page.forceActiveFocus()
            find(t.page, "order").select(1)
            compare(last(t.app), "albums frequent," + pageSize + ",0")
            compare(t.grid.count, 0)
            t.app.albums = JSON.stringify(albumsFrom(5, 1))
            t.app.end("albums", "ok")
            compare(t.grid.count, 1)
        }

        function test_every_sort_asks_its_key() {
            var t = openAlbums(3)
            var keys = ["newest", "frequent", "recent", "name", "artist", "highest", "random", "starred"]
            for (var i = 0; i < keys.length; i++) {
                find(t.page, "order").select(i)
                compare(last(t.app), "albums " + keys[i] + "," + pageSize + ",0")
            }
        }

        // Page by page, until one comes that is not full. An album that moved comes once.
        function test_the_list_grows_as_it_is_scrolled() {
            var t = openAlbums(pageSize)
            compare(t.app.count("albums"), 1)
            t.grid.positionViewAtEnd()
            tryVerify(function () { return t.app.count("albums") === 2 })
            compare(last(t.app), "albums newest," + pageSize + "," + pageSize)
            var before = t.grid.contentY
            t.app.albums = JSON.stringify(albumsFrom(pageSize - 1, 4))
            t.app.end("albums", "ok")
            compare(t.grid.count, pageSize + 3)
            compare(t.grid.contentY, before)
            t.grid.positionViewAtEnd()
            wait(50)
            compare(t.app.count("albums"), 2)
        }

        function test_a_page_that_failed_is_asked_again() {
            var t = open()
            t.page.tab = albumsTab
            t.app.end("albums", "failed", "server gone")
            verify(Probe.states(t.page).some(function (s) { return s.text.indexOf("server gone") >= 0 }))
            wait(50)
            mouseClick(find(t.page, "again"))
            compare(t.app.count("albums"), 2)
        }

        function test_an_album_shows_its_songs_by_disc() {
            var t = openAlbum()
            compare(find(t.page, "facts").text, "2019 · 5 min")
            compare(find(t.page, "tags").text, "Jazz")
            compare(t.songs.count, 3)
            var named = [0, 1, 2].map(function (i) { return find(t.songs.itemAtIndex(i), "disc").visible })
            compare(named, [true, false, true])
        }

        // Played from the song tapped; what plays is shown then.
        function test_an_album_is_played() {
            var t = openAlbum()
            mouseClick(find(t.songs.itemAtIndex(1), "song"), 60, 10)
            compare(last(t.app), 'playFrom ["a","b","c"],1,next,welcome')
            compare(t.page.tab, 0)
            compare(find(t.page, "tabBar").currentIndex, 0)
            t.page.tab = albumsTab
            wait(50)
            mouseClick(find(t.page, "playAlbum"))
            compare(last(t.app), 'playFrom ["a","b","c"],0,next,welcome')
        }

        function test_songs_are_added_to_the_queue() {
            var t = openAlbum()
            var played = t.app.count("playFrom")
            mouseClick(find(t.songs.itemAtIndex(2), "add"))
            compare(last(t.app), 'queueAdd ["c"],end')
            mouseClick(find(t.page, "addAlbum"))
            compare(last(t.app), 'queueAdd ["a","b","c"],end')
            compare(t.app.count("playFrom"), played)
            compare(t.page.tab, albumsTab)
        }

        function test_an_album_leads_to_its_artist_and_back() {
            var t = openAlbum()
            mouseClick(find(t.page, "artist"), 5, 5)
            compare(last(t.app), "artist ar")
            t.app.artist = JSON.stringify({ id: "ar", name: "Ada", albums: albumsFrom(7, 2) })
            t.app.end("artist", "ok")
            var pages = find(t.page, "pages")
            tryCompare(pages, "busy", false)
            compare(pages.depth, 3)
            compare(find(pages.currentItem, "name").text, "Ada")
            compare(find(pages.currentItem, "albums").count, 2)
            mouseClick(find(pages.currentItem, "goBack"))
            compare(pages.depth, 2)
            tryCompare(pages, "busy", false)
            mouseClick(find(pages.currentItem, "goBack"))
            compare(pages.depth, 1)
        }

        // "Suchen" with `words` typed and the hits in.
        function search(words, found) {
            var t = open()
            t.page.tab = searchTab
            wait(50)
            find(t.page, "words").text = words
            tryVerify(function () { return t.app.count("find") === 1 })
            t.app.found = JSON.stringify(found)
            t.app.end("find", found.songs.length + found.albums.length + found.artists.length > 0 ? "ok" : "empty")
            wait(50)
            t.hits = find(t.page, "hits")
            return t
        }

        function titles(t) { return find(t.page, "hits").model.map(function (row) { return row.title }).join(", ") }

        function test_the_search_finds_every_kind() {
            var t = search("et", { songs: [song("a", 1, 1)], albums: albumsFrom(0, 1), artists: [{ id: "ar", name: "Etta", count: 2, cover: null }] })
            compare(last(t.app), "find et,12")
            compare(titles(t), "Wetter, Etta, Album 0, Title a".replace("Wetter", t.hits.model[0].title))
            compare(t.hits.model[0].kind, "mode")
            mouseClick(find(t.hits.itemAtIndex(3), "add"))
            compare(last(t.app), 'queueAdd ["a"],end')
            mouseClick(find(t.hits.itemAtIndex(3), "hit"), 80, 10)
            compare(last(t.app), 'playFrom ["a"],0,next,welcome')
            compare(t.page.tab, 0)
            t.page.tab = searchTab
            wait(50)
            mouseClick(find(t.hits.itemAtIndex(1), "hit"), 80, 10)
            compare(last(t.app), "artist ar")
        }

        // The modes are there at once; that the server is still asked, or failed, is said too.
        function test_the_rest_of_the_search_is_accounted_for() {
            var t = open()
            t.page.tab = searchTab
            find(t.page, "words").text = "we"
            tryVerify(function () { return t.app.count("find") === 1 })
            var note = find(t.page, "searchNote")
            verify(note.visible)
            t.app.end("find", "failed", "server gone")
            verify(note.visible)
            verify(note.text.indexOf("server gone") >= 0, note.text)
            find(t.page, "words").text = "wet"
            tryVerify(function () { return t.app.count("find") === 2 })
            t.app.end("find", "empty")
            verify(!note.visible)
        }

        // Ctrl+F leads to the field from anywhere, also from an album found before.
        function test_ctrl_f_leads_to_the_field() {
            var t = search("ada", { songs: [], albums: albumsFrom(0, 1), artists: [] })
            mouseClick(find(t.hits.itemAtIndex(0), "hit"), 80, 10)
            tryCompare(find(t.page, "pages"), "depth", 2)
            tryCompare(find(t.page, "pages"), "busy", false)
            keyClick(Qt.Key_F, Qt.ControlModifier)
            compare(find(t.page, "pages").depth, 1)
            tryVerify(function () { return find(t.page, "words").activeFocus })
            find(t.page, "tabBar").forceActiveFocus()
            keyClick(Qt.Key_F, Qt.ControlModifier)
            tryVerify(function () { return find(t.page, "words").activeFocus })
        }

        function playing(paused) {
            return { status: JSON.stringify({ song: { id: "s", title: "T", artist: "A" }, paused: paused }),
                     settings: JSON.stringify({ output: { volume: 0.5 } }) }
        }

        function test_space_toggles_and_the_search_field_keeps_it() {
            var t = open(playing(false))
            t.page.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(last(t.app), "pause ")
            t.app.status = playing(true).status
            keyClick(Qt.Key_Space)
            compare(last(t.app), "resume ")

            t.page.tab = searchTab
            var field = find(t.page, "words")
            tryVerify(function () { return field.activeFocus })
            var before = t.app.calls.length
            keyClick(Qt.Key_Space)
            compare(field.text, " ")
            compare(t.app.calls.length, before)

            // A focused button takes Space for itself.
            t.page.tab = 0
            var skip = find(t.page, "skip")
            skip.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(last(t.app), "skip ")
        }

        // In the album filters Space picks a value or presses a chip: it does not pause.
        function test_space_in_the_filters_does_not_pause() {
            var t = open(playing(false))
            t.page.tab = albumsTab
            t.app.albums = JSON.stringify(albumsFrom(0, 3))
            t.app.end("albums", "ok")
            wait(50)
            mouseClick(find(t.page, "addFilter"))
            var popup = find(t.page, "filterPopup")
            tryCompare(popup, "opened", true)
            t.app.albums = JSON.stringify(albumsFrom(0, 3).map(function (a) { a.genre = "Jazz"; return a }))
            t.app.end("albums", "ok")
            wait(50)
            mouseClick(findChild(popup.contentItem, "section:genre"))
            var values = findChild(popup.contentItem, "filterValues")
            keyClick(Qt.Key_Down)
            var before = t.app.calls.length
            values.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(t.app.calls.length, before)
            var section = findChild(popup.contentItem, "section:genre")
            section.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(t.app.calls.length, before)
            verify(section.checked)
            var chip = find(t.page, "pick:Jazz")

            keyClick(Qt.Key_Escape)
            tryCompare(popup, "visible", false)
            chip.forceActiveFocus()
            before = t.app.calls.length
            keyClick(Qt.Key_Space)
            compare(t.app.calls.filter(function (c) { return c.kind === "pause" }).length, 0)
        }

        // Held down, a key acts once; only the volume keeps stepping.
        function test_held_keys_act_once() {
            var t = open(playing(false))
            var names = ["Space", "Ctrl+Right", "Ctrl+Left", "Ctrl+Up", "Ctrl+Down", "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5"]
            names.forEach(function (name) {
                var key = findChild(t.page, "key " + name)
                verify(key, name)
                compare(key.autoRepeat, name === "Ctrl+Up" || name === "Ctrl+Down", name)
            })
        }

        function test_ctrl_keys_skip_back_and_set_the_volume() {
            var t = open(playing(false))
            t.page.forceActiveFocus()
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            compare(last(t.app), "skip ")
            keyClick(Qt.Key_Left, Qt.ControlModifier)
            compare(last(t.app), "back ")
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            compare(last(t.app), "setSetting output.volume,0.55")
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            compare(last(t.app), "setSetting output.volume,0.45")
            t.app.settings = JSON.stringify({ output: { volume: 1 } })
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            compare(last(t.app), "setSetting output.volume,1")
            t.app.settings = JSON.stringify({ output: { volume: 0.02 } })
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            compare(last(t.app), "setSetting output.volume,0")
        }

        // Beside the tabs, on every one of them, narrow and wide.
        function test_the_gear_opens_the_settings_from_every_tab_data() {
            return [{ tag: "narrow", width: 460 }, { tag: "wide", width: 1100 }]
        }
        function test_the_gear_opens_the_settings_from_every_tab(data) {
            var t = open()
            t.page.width = data.width
            for (var tab = 0; tab <= modesTab; tab++) {
                t.page.tab = tab
                wait(50)
                var gear = gearOf(t.page)
                verify(gear, "no gear on tab " + tab)
                var at = gear.mapToItem(t.page, 0, 0)
                verify(at.x >= 0 && at.x + gear.width <= t.page.width, "gear outside on tab " + tab)
                var before = fakeWindow.settingsOpened
                mouseClick(gear)
                compare(fakeWindow.settingsOpened, before + 1)
                verify(!gear.activeFocus, "the gear holds the keys")
                verify(gear.Accessible.name.length > 0)
                verify(gear.QQC2.ToolTip.text.indexOf("+,") > 0)
            }
        }
        // The one of the two that shows.
        function gearOf(page) {
            return [findChild(page, "gear"), findChild(page, "sideGear")].filter(function (g) { return g && g.visible })[0]
        }

        // It follows the keys.
        function test_the_volume_is_in_the_card() {
            var t = open(playing(false))
            compare(t.page.actions.length, 0)
            var slider = find(t.page, "volume")
            compare(slider.value, 0.5)
            t.page.forceActiveFocus()
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            t.app.settings = JSON.stringify({ output: { volume: JSON.parse(t.app.calls[t.app.calls.length - 1].args[1]) } })
            fuzzyCompare(slider.value, 0.55, 0.001)
        }

        function test_ctrl_digits_open_the_tabs() {
            var t = open()
            t.page.forceActiveFocus()
            keyClick(Qt.Key_3, Qt.ControlModifier)
            compare(t.page.tab, albumsTab)
            keyClick(Qt.Key_4, Qt.ControlModifier)
            compare(t.page.tab, stationsTab)
            keyClick(Qt.Key_5, Qt.ControlModifier)
            compare(t.page.tab, modesTab)
            keyClick(Qt.Key_2, Qt.ControlModifier)
            compare(t.page.tab, searchTab)
            keyClick(Qt.Key_1, Qt.ControlModifier)
            compare(t.page.tab, 0)
        }

        function test_ctrl_one_leaves_the_side_card_when_wide() {
            var t = open()
            t.page.width = 900
            tryVerify(function () { return t.page.wide })
            t.page.forceActiveFocus()
            keyClick(Qt.Key_3, Qt.ControlModifier)
            compare(t.page.tab, albumsTab)
            keyClick(Qt.Key_1, Qt.ControlModifier)
            compare(t.page.tab, albumsTab)
        }

        // An album open in the player must not take the key from the page above it.
        function test_back_belongs_to_the_page_on_top() {
            var window = createTemporaryObject(windowMaker, root)
            var app = createTemporaryObject(fakeMaker, root)
            var page = window.pageStack.push(maker, { app: app, window: window })
            page.tab = albumsTab
            find(page, "pages").parent.openAlbum("al0")
            window.pageStack.push(overMaker)
            compare(window.pageStack.currentIndex, 1)
            window.requestActivate()
            tryCompare(window, "active", true)
            wait(50)
            keyClick(Qt.Key_Left, Qt.AltModifier)
            tryCompare(window.pageStack, "currentIndex", 0)
            compare(find(page, "pages").depth, 2)
            wait(50)
            keyClick(Qt.Key_Left, Qt.AltModifier)
            compare(find(page, "pages").depth, 1)
            // The other tests' keys go to their own window again.
            window.close()
            root.Window.window.requestActivate()
            tryCompare(root.Window, "active", true)
        }

        // Plays change these orders; back at the list's top it is asked anew, quietly.
        function test_recent_albums_are_asked_anew() {
            var t = openAlbums(3)
            find(t.page, "order").select(2)
            t.app.albums = JSON.stringify(albumsFrom(0, 3))
            t.app.end("albums", "ok")
            t.page.tab = 0
            t.page.tab = albumsTab
            compare(last(t.app), "albums recent," + pageSize + ",0")
            compare(t.grid.count, 3, "the old ones stay until then")
            t.app.albums = JSON.stringify(albumsFrom(2, 1).concat(albumsFrom(0, 2)))
            t.app.end("albums", "ok")
            compare(t.grid.count, 3)
            compare(t.grid.model.get(0).album.id, "al2")
        }

        // A rating changes the order by rating: back on the tab it is asked anew too.
        function test_rated_albums_are_asked_anew() {
            var t = openAlbums(3)
            find(t.page, "order").select(5)
            t.app.albums = JSON.stringify(albumsFrom(0, 3))
            t.app.end("albums", "ok")
            var asked = t.app.count("albums")
            t.page.tab = 0
            t.page.tab = albumsTab
            compare(t.app.count("albums"), asked + 1)
            compare(last(t.app), "albums highest," + pageSize + ",0")
        }

        // Asked once the hand rests, not at every letter.
        function test_typing_asks_once() {
            var t = open()
            t.page.tab = searchTab
            wait(50)
            "neon".split("").forEach(function (letter) { keyClick(letter) })
            compare(find(t.page, "words").text, "neon", "the field has the focus")
            compare(t.app.count("find"), 0)
            tryVerify(function () { return t.app.count("find") === 1 })
            compare(last(t.app), "find neon,12")
        }

        // The hits of the words before are gone at the next letter, and a late answer stays out.
        function test_old_hits_do_not_stay() {
            var t = search("ada", { songs: [song("a", 1, 1)], albums: [], artists: [] })
            compare(t.hits.count, 1)
            find(t.page, "words").text = "adab"
            compare(t.hits.count, 0)
            t.app.end("find", "ok")
            compare(t.hits.count, 0)
        }

        function test_nothing_found_says_so() {
            var t = search("zzz", { songs: [], albums: [], artists: [] })
            verify(Probe.states(t.page).some(function (s) { return /Nichts gefunden|Nothing found/.test(s.title) }))
        }

        function test_without_words_there_are_albums_for_today() {
            var t = open()
            t.page.tab = searchTab
            compare(t.app.count("picks"), 1)
            var picks = albumsFrom(0, 3)
            picks[0].reason = "often"
            picks[1].reason = "longAgo"
            picks[2].reason = "barely"
            t.app.picks = JSON.stringify(picks)
            t.app.end("picks", "ok")
            wait(50)
            var pick = find(t.page, "pick")
            verify(/oft gehört|played often/.test(pick.caption), pick.caption)
            mouseClick(pick)
            compare(last(t.app), "album al0")
        }

        function rowsNamed(item, name) {
            var own = item.objectName === name ? [item] : []
            return Array.from(item.children).reduce(function (rows, child) {
                return rows.concat(rowsNamed(child, name))
            }, own)
        }

        function test_what_was_begun_goes_on() {
            var t = open()
            t.page.tab = searchTab
            compare(rowsNamed(t.page, "begun").length, 0)
            var one = song("a", 1, 1)
            one.album = "Album one"
            t.app.begun = JSON.stringify([
                { id: 7, kind: "radio", count: null, named: one, song: song("b", 1, 1), position: 63.5 },
                { id: 8, kind: "album", count: null, named: one, song: song("b", 1, 1), position: 5 },
                { id: 9, kind: "songs", count: 4, named: null, song: song("c", 1, 1), position: 5 }])
            wait(50)
            var rows = rowsNamed(t.page, "begun")
            verify(/Title a/.test(rows[0].text), rows[0].text)
            compare(rows[0].subtitle, "Title b")
            compare(rows[0].meta, "1:03")
            compare(rows[1].text, "Album one")
            verify(/4 Songs/i.test(rows[2].text), rows[2].text)

            mouseClick(find(rows[1], "forget"))
            compare(last(t.app), "forget 8")
            compare(t.app.count("takeUp"), 0)
            mouseClick(rows[0], 80, 10)
            compare(last(t.app), "takeUp 7")
            compare(t.page.tab, 0)
        }

        function test_a_queue_of_another_device_says_where_from() {
            var t = open()
            t.page.tab = searchTab
            var yesterday = Date.now() / 1000 - 24 * 3600
            t.app.begun = JSON.stringify([
                { id: 7, kind: "songs", count: 2, named: null, song: song("b", 1, 1), position: 63.5,
                  from: "handy", changed: yesterday },
                { id: 8, kind: "songs", count: 2, named: null, song: song("c", 1, 1), position: 5 }])
            wait(50)
            var rows = rowsNamed(t.page, "begun")
            var from = Lang.t("von handy, gestern", "from handy, yesterday")
            compare(rows[0].subtitle, from + " · Title b")
            compare(rows[0].meta, "1:03")
            compare(rows[1].subtitle, "Title c")
        }

        function test_a_mode_is_opened() {
            var t = open()
            t.page.tab = modesTab
            var list = find(t.page, "modes")
            compare(list.count, 1, "this player is not among them")
            wait(50)
            mouseClick(list.itemAtIndex(0))
            tryCompare(fakeWindow, "opened", "wetter")
        }

        function test_the_tempo_keys() {
            var t = open({ status: JSON.stringify({ song: { id: "a", title: "A", artist: "X" }, tempo: 110 }) })
            keyClick(Qt.Key_Plus, Qt.ControlModifier)
            compare(last(t.app), "setTempo 115")
            keyClick(Qt.Key_Equal, Qt.ControlModifier)
            compare(last(t.app), "setTempo 115")
            compare(t.app.count("setTempo"), 2)
            keyClick(Qt.Key_Minus, Qt.ControlModifier)
            compare(last(t.app), "setTempo 105")
            keyClick(Qt.Key_0, Qt.ControlModifier)
            compare(last(t.app), "setTempo 100")
        }

        // Changed unseen, the next song would start at another tempo.
        function test_without_a_song_the_tempo_keys_do_nothing() {
            var t = open({ status: JSON.stringify({ song: null, tempo: 100 }) })
            keyClick(Qt.Key_Plus, Qt.ControlModifier)
            keyClick(Qt.Key_Equal, Qt.ControlModifier)
            keyClick(Qt.Key_Minus, Qt.ControlModifier)
            compare(t.app.count("setTempo"), 0)
        }

        function test_without_a_tempo_its_keys_do_nothing() {
            var t = open({ status: JSON.stringify({ song: null, tempo: null }) })
            keyClick(Qt.Key_Plus, Qt.ControlModifier)
            keyClick(Qt.Key_0, Qt.ControlModifier)
            compare(t.app.count("setTempo"), 0)
        }
    }
}
