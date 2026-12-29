import QtQuick
import QtTest
import "../lang.js" as Lang
import "../commands.js" as Commands

// The DJ in "Jetzt": its switch above the queue, its guests told apart, and the palette.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "Dj"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        function t_(de, en) { return Lang.t(de, en) }
        function song(id, starred) {
            return { id: id, title: "Title " + id, artist: "Ada", duration: 100, cover: null, starred: !!starred }
        }
        function entry(key, id, guest, starred) {
            return { key: key, broken: false, next: false, guest: guest || null, song: song(id, starred) }
        }
        // a plays; then own b, a guest, own c, another guest.
        function queue() {
            return JSON.stringify({ playing: 1, waits: null, entries: [
                entry(1, "a"), entry(2, "b"), entry(3, "g", "never-heard"), entry(4, "c"), entry(5, "h", "loved", true)] })
        }

        function open(props, width) {
            var all = { queue: queue(), status: JSON.stringify({ song: song("a"), position: 10, length: 100, paused: false }),
                        settings: JSON.stringify({ dj: "rare" }) }
            for (var key in props || {}) {
                all[key] = props[key]
            }
            var app = createTemporaryObject(fakeMaker, root, all)
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, width: width || root.width, height: root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }
        function find(item, name) {
            var found = findChild(item, name)
            verify(found, name)
            return found
        }
        // The row's song line, `at` in the list of what comes.
        function line(t, at) {
            var list = find(t.page, "coming")
            list.forceLayout()
            return find(list.itemAtIndex(at), "song")
        }
        // The DJ's sign before the row's title; "" on an own song.
        function mark(t, at) {
            return find(line(t, at), "djMark").text
        }
        function said(t, kind) {
            return t.app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args })
        }

        function test_the_switch_shows_the_level_and_sets_it() {
            var t = open()
            var levels = find(t.page, "djLevels")
            verify(levels.visible)
            compare(levels.currentIndex, 1)
            compare(levels.model, [t_("Aus", "Off"), t_("Selten", "Rare"), t_("Manchmal", "Sometimes"), t_("Oft", "Often")])

            mouseClick(levels, levels.width - 10, levels.height / 2)
            compare(said(t, "setSetting").pop(), ["dj", "\"often\""])
            // What the player says counts, not the tap.
            t.app.settings = JSON.stringify({ dj: "sometimes" })
            compare(levels.currentIndex, 2)

            levels.forceActiveFocus()
            keyClick(Qt.Key_Left)
            compare(said(t, "setSetting").pop(), ["dj", "\"rare\""])
        }

        function test_the_switch_fits_data() {
            return [{ tag: "phone", width: 360 }, { tag: "narrow", width: 460 }]
        }
        function test_the_switch_fits(data) {
            var t = open({}, data.width)
            var levels = find(t.page, "djLevels")
            var x = levels.mapToItem(t.page, 0, 0).x
            verify(x >= 0 && x + levels.width <= data.width, x + ", " + levels.width)
            verify(levels.width >= levels.implicitWidth, "segments are cut off: " + levels.width + " < " + levels.implicitWidth)
        }

        function test_on_a_station_there_is_no_switch() {
            var t = open({ status: JSON.stringify({ song: null, onAir: { id: "r", name: "Radio", state: "playing" } }) })
            var levels = findChild(t.page, "djLevels")
            verify(!levels || !levels.visible)
        }

        function test_a_guest_says_that_the_dj_brought_it_and_why() {
            var t = open()
            compare(line(t, 0).text, "Title b")
            compare(line(t, 0).subtitle, "Ada")
            compare(mark(t, 0), "")
            compare(line(t, 1).text, "Title g")
            compare(mark(t, 1), "✦")
            compare(line(t, 1).subtitle, "Ada · " + t_("vom DJ, nie gehört", "from the DJ, never heard"))
            compare(line(t, 3).subtitle, "Ada · " + t_("vom DJ, mit Herz", "from the DJ, with a heart"))
        }

        // A screen reader hears the song and why it is there, never that it is selected.
        function test_a_guest_is_read_with_its_reason_and_not_as_selected() {
            var t = open()
            var row = line(t, 1)
            compare(row.Accessible.name, "Title g")
            compare(row.Accessible.description, "Ada · " + t_("vom DJ, nie gehört", "from the DJ, never heard"))
            verify(!row.Accessible.selected)
            verify(!row.selected)
            verify(find(row, "djMark").Accessible.ignored)
        }

        function test_an_unknown_reason_says_only_the_dj() {
            var t = open({ queue: JSON.stringify({ playing: 1, waits: null,
                                                   entries: [entry(1, "a"), entry(2, "g", "alike")] }) })
            compare(line(t, 0).subtitle, "Ada · " + t_("vom DJ", "from the DJ"))
        }

        function test_each_reason_has_its_words_data() {
            return [
                { tag: "long-ago", starred: false, de: "lange nicht gehört", en: "not heard for long" },
                { tag: "loved", starred: false, de: "gut bewertet", en: "highly rated" },
                { tag: "often", starred: false, de: "oft gehört", en: "heard often" }
            ]
        }
        function test_each_reason_has_its_words(data) {
            var t = open({ queue: JSON.stringify({ playing: 1, waits: null,
                                                   entries: [entry(1, "a"), entry(2, "g", data.tag, data.starred)] }) })
            compare(line(t, 0).subtitle, "Ada · " + t_("vom DJ, ", "from the DJ, ") + t_(data.de, data.en))
        }

        function test_a_guest_is_taken_out_as_any_song() {
            var t = open()
            var list = find(t.page, "coming")
            mouseClick(find(list.itemAtIndex(1), "remove"))
            compare(said(t, "queueRemove").pop(), [3])
        }

        function test_a_guest_gone_by_keeps_its_mark() {
            var t = open({ queue: JSON.stringify({ playing: 3, waits: null, entries: [
                entry(1, "a"), entry(2, "g", "often"), entry(3, "b")] }) })
            var sides = find(t.page, "sides")
            sides.select(1)
            waitForRendering(t.page)
            compare(line(t, 0).text, "Title g")
            compare(mark(t, 0), "✦")
        }

        function test_the_playlist_is_saved_without_guests() {
            var t = open()
            mouseClick(find(t.page, "saveQueue"))
            var name = find(t.page, "playlistName")
            tryCompare(name, "activeFocus", true)
            keyClick(Qt.Key_Return)
            compare(said(t, "newPlaylist").pop()[1], JSON.stringify(["a", "b", "c"]))
        }

        function test_the_palette_has_every_level() {
            var words = function (lang) {
                return Commands.commands({}, lang)
                    .filter(function (c) { return c.id.indexOf("dj:") === 0 })
                    .map(function (c) { return c.id + " " + c.text })
            }
            compare(words("de"), ["dj:off DJ: aus", "dj:rare DJ: selten", "dj:sometimes DJ: manchmal", "dj:often DJ: oft"])
            compare(words("en"), ["dj:off DJ: off", "dj:rare DJ: rare", "dj:sometimes DJ: sometimes", "dj:often DJ: often"])

            var app = createTemporaryObject(fakeMaker, root)
            Commands.run({ app: app }, "dj:sometimes", "")
            compare(app.calls.pop().args, ["dj", "\"sometimes\""])
        }
    }
}
