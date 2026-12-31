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

        // What the app says of the song playing, with `more`.
        function status(more) {
            var all = { song: song("a"), position: 10, length: 100, paused: false, guests: true }
            for (var key in more) {
                all[key] = more[key]
            }
            return JSON.stringify(all)
        }

        function open(props, width) {
            // The pointer still rests where the last test left it: a hint there takes the tap.
            mouseMove(root, 0, 0)
            var all = { queue: queue(), status: status({}),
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

        // "Keep the mood" brings three at once: not every second song is a guest.
        function test_the_hint_of_a_level_fits_the_mode() {
            var t = open()
            var levels = find(t.page, "djLevels")
            compare(levels.tooltips[3], t_("Jeder 2. Song ist ein Gast", "A guest every 2 songs"))

            t.app.settings = JSON.stringify({ dj: "often", "dj-mode": "mood" })
            compare(levels.tooltips[3], t_("Nach jedem eigenen Song kommen 3 Gäste", "3 guests after every song of yours"))
            compare(levels.tooltips[1], t_("Nach je 5 eigenen Songs kommen 3 Gäste", "3 guests after every 5 songs of yours"))
        }

        // Nothing was sent back (no service, or it said no): the switch shows what holds.
        function test_a_refused_level_leaves_the_switch_where_it_is() {
            var t = open()
            var levels = find(t.page, "djLevels")
            mouseClick(levels, levels.width - 10, levels.height / 2)
            compare(levels.currentIndex, 1)
            mouseClick(levels, levels.width - 10, levels.height / 2)
            compare(said(t, "setSetting").length, 2)
        }

        // Stations, radios, mixes and modes: the service says the queue takes no guests.
        function test_a_queue_that_takes_no_guests_has_no_switch_data() {
            return [{ tag: "station of klang", more: { guests: false, station: "long-ago" } },
                    { tag: "internet radio", more: { guests: false, song: null,
                                                     onAir: { id: "r", name: "Radio", state: "playing" } } },
                    { tag: "not told", more: { guests: undefined } }]
        }
        function test_a_queue_that_takes_no_guests_has_no_switch(data) {
            var t = open({ status: status(data.more) })
            var levels = findChild(t.page, "djLevels")
            verify(!levels || !levels.visible)
        }

        function test_without_a_queue_there_is_no_switch() {
            var t = open({ queue: JSON.stringify({ playing: null, waits: null, entries: [] }), status: status({ song: null }) })
            var levels = findChild(t.page, "djLevels")
            verify(!levels || !levels.visible)
        }

        function test_each_level_says_how_often() {
            var every = function (n) { return t_("Jeder %1. Song ist ein Gast", "A guest every %1 songs").arg(n) }
            var levels = find(open().page, "djLevels")
            compare(levels.tooltips, [t_("Keine Gäste", "No guests"), every(6), every(4), every(2)])
        }

        function test_repeating_is_said_to_hold_the_guests_off() {
            var held = t_("Beim Wiederholen kommen keine Gäste", "No guests while repeating")
            var levels = find(open({ status: status({ repeat: "all" }) }).page, "djLevels")
            compare(levels.tooltips, [t_("Keine Gäste", "No guests"), held, held, held])
        }

        function test_a_guest_says_that_the_dj_brought_it_and_why() {
            var t = open()
            compare(line(t, 0).text, "Title b")
            compare(line(t, 0).subtitle, "Ada")
            compare(mark(t, 0), "")
            compare(line(t, 1).text, "Title g")
            compare(mark(t, 1), "✦")
            compare(line(t, 1).subtitle, t_("vom DJ, nie gehört", "from the DJ, never heard") + " · Ada")
            compare(line(t, 3).subtitle, t_("vom DJ, mit Herz", "from the DJ, with a heart") + " · Ada")
        }

        // A screen reader hears the song and why it is there, never that it is selected.
        function test_a_guest_is_read_with_its_reason_and_not_as_selected() {
            var t = open()
            var row = line(t, 1)
            compare(row.Accessible.name, "Title g")
            compare(row.Accessible.description, t_("vom DJ, nie gehört", "from the DJ, never heard") + " · Ada")
            verify(!row.Accessible.selected)
            verify(!row.selected)
            verify(find(row, "djMark").Accessible.ignored)
        }

        function test_an_unknown_reason_says_only_the_dj() {
            var t = open({ queue: JSON.stringify({ playing: 1, waits: null,
                                                   entries: [entry(1, "a"), entry(2, "g", "from-a-later-klang")] }) })
            compare(line(t, 0).subtitle, t_("vom DJ", "from the DJ") + " · Ada")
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
            compare(line(t, 0).subtitle, t_("vom DJ, ", "from the DJ, ") + t_(data.de, data.en) + " · Ada")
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

        function test_saving_says_that_guests_stay_out() {
            var t = open()
            var button = find(t.page, "saveQueue")
            compare(button.text, t_("Als Playlist sichern, ohne die Gäste des DJ",
                                    "Save as playlist, without the DJ's guests"))
            t.app.queue = JSON.stringify({ playing: 1, waits: null, entries: [entry(1, "a"), entry(2, "b")] })
            compare(button.text, t_("Als Playlist sichern", "Save as playlist"))
        }

        // Only guests left: the button is off and says why, under the pointer too.
        function test_a_queue_of_guests_only_says_why_it_is_not_saved() {
            var t = open({ queue: JSON.stringify({ playing: 1, waits: null,
                                                   entries: [entry(1, "g", "often"), entry(2, "h", "often")] }) })
            var button = find(t.page, "saveQueue")
            var why = t_("Nur Gäste des DJ: nichts zu sichern", "Only the DJ's guests: nothing to save")
            verify(!button.enabled)
            compare(button.Accessible.description, why)
            var hint = find(t.page, "saveHint")
            verify(!hint.shown)
            mouseMove(button, button.width / 2, button.height / 2)
            tryCompare(hint, "shown", true)
            compare(hint.why, why)
        }

        // By keys, "−" hands the focus to the row that takes its place, the last one's to the
        // row before.
        function test_taken_out_by_keys_the_next_row_has_the_keys_data() {
            return [{ tag: "middle", at: 1, gone: 3, then: 1 }, { tag: "last", at: 3, gone: 5, then: 2 }]
        }
        function test_taken_out_by_keys_the_next_row_has_the_keys(data) {
            var t = open()
            var list = find(t.page, "coming")
            list.forceLayout()
            var button = find(list.itemAtIndex(data.at), "remove")
            button.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(said(t, "queueRemove").pop(), [data.gone])

            var left = JSON.parse(queue())
            left.entries = left.entries.filter(function (e) { return e.key !== data.gone })
            t.app.queue = JSON.stringify(left)
            tryVerify(function () {
                list.forceLayout()
                var row = list.itemAtIndex(data.then)
                return row !== null && findChild(row, "song").activeFocus
            })
        }

        // Whoever walked on before the list came keeps the keys where they are.
        function test_walked_on_the_keys_stay() {
            var t = open()
            var list = find(t.page, "coming")
            list.forceLayout()
            var button = find(list.itemAtIndex(1), "remove")
            button.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            var other = find(t.page, "saveQueue")
            other.forceActiveFocus(Qt.TabFocusReason)

            var left = JSON.parse(queue())
            left.entries = left.entries.filter(function (e) { return e.key !== 3 })
            t.app.queue = JSON.stringify(left)
            tryCompare(list, "count", 3)
            wait(50)
            verify(other.activeFocus)
        }

        // The song playing ends in the same moment: the neighbour is one row higher.
        function test_the_keys_go_to_the_neighbour_not_the_row() {
            var t = open()
            var list = find(t.page, "coming")
            list.forceLayout()
            var next = list.itemAtIndex(2).key
            var button = find(list.itemAtIndex(1), "remove")
            button.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)

            var first = list.itemAtIndex(0).key
            var left = JSON.parse(queue())
            left.entries = left.entries.filter(function (e) { return e.key !== 3 && e.key !== first })
            t.app.queue = JSON.stringify(left)
            tryVerify(function () {
                list.forceLayout()
                var row = list.itemAtIndex(0)
                return row !== null && row.key === next && findChild(row, "song").activeFocus
            })
        }

        function chip(t, id) { return find(t.page, "djMode:" + id) }

        function test_the_modes_show_the_chosen_one_and_set_another() {
            var t = open({ settings: JSON.stringify({ dj: "rare", "dj-mode": "bridge" }) })
            verify(chip(t, "bridge").checked)
            verify(!chip(t, "discover").checked)
            verify(find(t.page, "djSays").text.length > 0)
            verify(!find(t.page, "djLocked").visible)

            mouseClick(chip(t, "similar"))
            compare(said(t, "setSetting").pop(), ["dj-mode", "\"similar\""])
            // What the player says counts, not the tap.
            verify(chip(t, "bridge").checked)

            chip(t, "mood").forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(said(t, "setSetting").pop(), ["dj-mode", "\"mood\""])
        }

        function test_no_mode_while_the_dj_is_off() {
            var t = open({ settings: JSON.stringify({ dj: "off" }) })
            verify(!chip(t, "discover").visible)
            verify(!find(t.page, "djSays").visible)
        }

        function test_without_audiomuse_some_modes_are_locked_and_say_why() {
            var t = open({ muse: false })
            var locked = ["similar", "same-time", "mood"]
            for (var i = 0; i < locked.length; i++) {
                verify(!chip(t, locked[i]).enabled, locked[i])
                mouseClick(chip(t, locked[i]))
            }
            compare(said(t, "setSetting").length, 0)
            for (var id of ["discover", "same-artist", "bridge"]) {
                verify(chip(t, id).enabled, id)
            }
            var why = find(t.page, "djLocked")
            verify(why.visible)
            verify(why.text.indexOf("AudioMuse-AI") >= 0, why.text)
        }

        function test_every_mode_fits_data() {
            return [{ tag: "phone", width: 360 }, { tag: "narrow", width: 460 }, { tag: "wide", width: 900 }]
        }
        function test_every_mode_fits(data) {
            var t = open({}, data.width)
            var ids = ["discover", "similar", "same-artist", "same-time", "bridge", "mood"]
            for (var i = 0; i < ids.length; i++) {
                var item = chip(t, ids[i])
                verify(item.visible, ids[i])
                var x = item.mapToItem(t.page, 0, 0).x
                verify(x >= 0 && x + item.width <= data.width, ids[i] + " at " + x + ", " + item.width)
            }
        }

        function test_a_guest_says_why_in_every_mode_data() {
            return [{ tag: "similar", de: "klingt ähnlich", en: "sounds alike" },
                    { tag: "same-artist", de: "gleicher Künstler", en: "same artist" },
                    { tag: "same-time", de: "gleiche Zeit", en: "same time" },
                    { tag: "bridge", de: "als Brücke", en: "as a bridge" },
                    { tag: "mood", de: "gleiche Stimmung", en: "same mood" }]
        }
        function test_a_guest_says_why_in_every_mode(data) {
            var list = JSON.stringify({ playing: 1, waits: null,
                                        entries: [entry(1, "a"), entry(2, "g", data.tag)] })
            var t = open({ queue: list })
            var line_ = line(t, 0).subtitle
            verify(line_.indexOf(t_(data.de, data.en)) >= 0, line_)
        }

        function test_the_palette_has_every_mode() {
            var modes = function (muse) {
                return Commands.commands({ muse: muse }, "de")
                    .filter(function (c) { return c.id.indexOf("djmode:") === 0 })
                    .map(function (c) { return c.id })
            }
            compare(modes(true).length, 6)
            compare(modes(false), ["djmode:discover", "djmode:same-artist", "djmode:bridge"])

            var app = createTemporaryObject(fakeMaker, root)
            Commands.run({ app: app }, "djmode:bridge", "")
            compare(app.calls.pop().args, ["dj-mode", "\"bridge\""])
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
