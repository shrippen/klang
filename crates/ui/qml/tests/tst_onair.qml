import QtQuick
import QtTest
import ".."
import "../lang.js" as Lang
import "../radio.js" as Radio
import "../commands.js" as Commands

// Internet radio against the fake app: the list on the stations tab, tuning in, the states,
// the way back, the sleep timer, "Jetzt" and the miniplayer.
Item {
    id: root
    width: 900
    height: 760

    QtObject {
        id: shell
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }]
        function openMode(id) {}
    }

    TestCase {
        name: "OnAir"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component tabMaker: Qt.createComponent(Qt.resolvedUrl("../StationsTab.qml"))
        property Component nowMaker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component miniMaker: Qt.createComponent(Qt.resolvedUrl("../MiniPlayer.qml"))
        property Component barMaker: Qt.createComponent(Qt.resolvedUrl("../ModePage.qml"))

        readonly property var radios: [{ id: "r1", name: "Welle Eins", cover: null }, { id: "r2", name: "Zwei", cover: null }]

        function t2(de, en) { return Lang.de ? de : en }

        function status(air, more) {
            var onAir = Object.assign({ id: "r1", name: "Welle Eins", cover: null, homePage: null,
                                        state: "playing", title: "", song: null, why: "" }, air || {})
            return JSON.stringify(Object.assign({ song: null, position: 65, length: null, paused: false,
                                                  onAir: onAir }, more || {}))
        }
        function waiting() {
            return JSON.stringify({ playing: 1, waits: 12, entries: [
                { key: 1, broken: false, next: false, song: { id: "a", title: "A", artist: "Ada", duration: 90 } }] })
        }
        function open(maker, props, state) {
            var fake = createTemporaryObject(fakeMaker, root, state || {})
            verify(fake, fakeMaker.errorString())
            var item = createTemporaryObject(maker, root, Object.assign({ app: fake }, props))
            verify(item, maker.errorString())
            waitForRendering(item)
            return { app: fake, item: item }
        }
        function tab(width, state) {
            var t = open(tabMaker, { width: width, height: 700 }, state)
            t.app.radios = JSON.stringify(radios)
            t.app.end("radios", "ok")
            tryVerify(function () { return rows(t).length === 2 })
            return t
        }
        function find(t, name) {
            var found = findChild(t.item, name)
            verify(found, name)
            return found
        }
        function rows(t) {
            var list = find(t, "radios")
            var found = []
            for (var i = 0; i < list.count; i++) {
                if (list.itemAtIndex(i)) {
                    found.push(list.itemAtIndex(i))
                }
            }
            return found
        }
        function sent(t) {
            return t.app.calls.map(function (c) { return (c.kind + " " + c.args.join(" ")).trim() })
                .filter(function (c) { return !/^(cover|load|watch|unwatch)/.test(c) && c !== "radios" && c !== "stations" })
        }

        function test_the_radios_are_asked_for_with_the_tab() {
            var t = open(tabMaker, { width: 420, height: 700 })
            compare(t.app.count("radios"), 1)
            t.app.end("radios", "empty")
            compare(find(t, "radioLoad").shown, "empty")
            verify(find(t, "radioLoad").emptyText.indexOf("Navidrome") >= 0)
        }

        function test_the_radios_stand_under_the_dial_or_beside_it() {
            var narrow = tab(420)
            var list = find(narrow, "radios")
            var at = list.mapToItem(narrow.item, 0, 0)
            verify(at.y > 700 * 0.5, "under: " + at.y)
            verify(rows(narrow)[1].mapToItem(narrow.item, 0, 0).y < 700)
            var wide = tab(820)
            at = find(wide, "radios").mapToItem(wide.item, 0, 0)
            verify(at.x > 820 * 0.5 && at.y < 100, "beside: " + at.x + " " + at.y)
        }

        function test_a_tap_and_enter_tune_in() {
            var t = tab(420)
            mouseClick(rows(t)[0])
            rows(t)[1].forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(sent(t), ["tuneLive r1", "tuneLive r2"])
            compare(rows(t)[0].Accessible.name, "Welle Eins")
        }

        function test_a_station_that_does_not_start_is_said() {
            var t = tab(420)
            var line = find(t, "radioFailure")
            verify(!line.visible)
            mouseClick(rows(t)[0])
            t.app.end("tuneLive", "failed", "no such internet radio")
            tryCompare(line, "visible", true)
            verify(line.text.indexOf(t2("den Sender gibt es nicht mehr", "not there any more")) >= 0, line.text)
            // The next one that plays ends it.
            mouseClick(rows(t)[1])
            verify(!line.visible)
            t.app.end("tuneLive", "ok")
            verify(!line.visible)
        }

        function test_a_failure_asked_by_the_palette_shows_in_the_list() {
            var t = tab(420)
            t.item.liveAsked = t.app.tuneLive("r1")
            t.app.end("tuneLive", "failed", "Navidrome does not answer")
            var line = find(t, "radioFailure")
            tryCompare(line, "visible", true)
            verify(line.text.indexOf("Navidrome does not answer") >= 0, line.text)
        }

        function test_the_name_is_not_said_twice() {
            var shown = function (maker, size) {
                var t = open(maker, size, { status: status() })
                return findChild(t.item, "nowLine").status.song
            }
            compare(shown(nowMaker, { width: 420, height: 740 }), { title: "Welle Eins", artist: "" })
            compare(shown(miniMaker, {}), { title: "Welle Eins", artist: "" })
        }

        function test_a_long_title_of_a_station_gets_two_lines() {
            var line = function (state) {
                return findChild(open(nowMaker, { width: 420, height: 740 }, { status: state }).item, "nowLine")
            }
            var on = line(status())
            compare(on.titleLines, 2)
            verify(on.holdTitleLines)
            compare(line(JSON.stringify({ song: { id: "a", title: "A", artist: "Ada", duration: 90 } })).titleLines, 1)
        }

        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        function inside(item, view) {
            var at = item.mapToItem(view, 0, 0)
            return at.x >= 0 && at.y >= 0 && at.x + item.width <= view.width && at.y + item.height <= view.height
        }

        // The window's two sizes, and the narrowest of the pictures: nothing to scroll for.
        function test_the_way_out_and_the_transport_are_in_sight_data() {
            var rows = []
            var sizes = [[1100, 760], [460, 760], [420, 740]]
            sizes.forEach(function (size) {
                ["playing", "failed"].forEach(function (state) {
                    rows.push({ tag: size[0] + " " + state, width: size[0], height: size[1], state: state })
                })
            })
            return rows
        }
        function test_the_way_out_and_the_transport_are_in_sight(row) {
            var why = row.state === "failed" ? "the station answers HTTP 404" : ""
            var fake = createTemporaryObject(fakeMaker, root, { status: status({ state: row.state, why: why }),
                                                                queue: waiting() })
            var page = createTemporaryObject(pageMaker, root, { app: fake, window: shell, width: row.width, height: row.height })
            verify(page, pageMaker.errorString())
            waitForRendering(page)
            wait(100)
            var view = findChild(page, "coming")
            var names = row.state === "failed" ? ["leaveLive", "retry", "play"] : ["leaveLive", "play"]
            names.forEach(function (name) {
                var item = findChild(findChild(page, "now"), name)
                verify(item && item.visible, name)
                tryVerify(function () { return inside(item, view) }, 2000,
                          name + " " + item.mapToItem(view, 0, 0) + " " + item.width + " in " + view.width + "x" + view.height)
            })
        }

        function test_every_state_is_as_high() {
            var t = open(nowMaker, { width: 420, height: 740 }, { status: status(), queue: waiting() })
            var play = findChild(t.item, "play")
            var at = function () { return play.mapToItem(t.item, 0, 0).y }
            var playing = at()
            var states = ["connecting", "buffering", "retrying", "paused", "failed"]
            states.forEach(function (state) {
                t.app.status = status({ state: state, why: "the station answers HTTP 404" })
                wait(50)
                compare(at(), playing, state)
            })
        }

        function test_the_live_line_has_no_knob() {
            var t = open(nowMaker, { width: 420, height: 740 }, { status: status() })
            verify(findChild(t.item, "liveLine").visible)
            compare(findChild(t.item, "seek").opacity, 0)
            t.app.status = JSON.stringify({ song: { id: "a", title: "A", artist: "Ada", duration: 90 } })
            tryCompare(findChild(t.item, "liveLine"), "visible", false)
            compare(findChild(t.item, "seek").opacity, 1)
        }

        function test_a_station_without_a_picture_shows_the_radio_sign() {
            var note = function (item) { return findChild(item, "coverNote").source }
            var now = open(nowMaker, { width: 420, height: 740 }, { status: status() })
            compare(note(now.item), "radio")
            now.app.status = JSON.stringify({ song: { id: "a", title: "A", artist: "Ada", duration: 90 } })
            tryVerify(function () { return note(now.item) === "media-album-cover" })
            compare(note(open(miniMaker, {}, { status: status() }).item), "radio")
            compare(note(rows(tab(420))[0]), "radio")
        }

        function test_the_one_on_pauses_and_goes_on() {
            var t = tab(420, { status: status({ title: "Ada - Song" }) })
            var row = rows(t)[0]
            verify(row.selected)
            verify(!rows(t)[1].selected)
            compare(row.subtitle, "Ada - Song · Live")
            mouseClick(row)
            t.app.status = status({ state: "paused" }, { paused: true })
            compare(rows(t)[0].subtitle, t2("Pausiert", "Paused"))
            mouseClick(rows(t)[0])
            compare(sent(t), ["pause", "resume"])
        }

        function test_reasons_are_translated() {
            compare(Radio.reason("the station answers HTTP 503", true), "der Sender meldet Fehler 503")
            compare(Radio.reason("something from the engine", true), "der Ton lässt sich nicht abspielen")
            compare(Radio.reason("", true), "")
            compare(Radio.told("Eins: the station is gone (HTTP 404)", true), "Eins: den Sender gibt es nicht mehr (Fehler 404)")
            compare(Radio.told("Navidrome does not answer", true), "Navidrome does not answer")
            compare(Radio.state({ state: "retrying", why: "the connection was ended" }, true),
                    "Verbindung verloren, neuer Versuch … (die Verbindung wurde beendet)")
            compare(Radio.state({ state: "playing", why: "" }, true), "")
        }

        function test_now_shows_the_station() {
            var t = open(nowMaker, { width: 420, height: 780 }, { status: status(), queue: waiting() })
            compare(find(t, "airState").text, "")
            verify(find(t, "leaveLive").visible)
            compare(find(t, "leaveLive").text, t2("Zurück zur Warteschlange", "Back to the queue"))
            compare(find(t, "length").text, "Live")
            compare(find(t, "position").text, "1:05")
            ;["seek", "back", "skip", "shuffle", "repeat", "read"].forEach(function (name) {
                verify(!find(t, name).enabled, name)
            })
            verify(find(t, "play").enabled)
            verify(!find(t, "heart").visible)
            verify(!find(t, "add").visible)
            verify(!find(t, "retry").visible)
            mouseClick(find(t, "play"))
            mouseClick(find(t, "leaveLive"))
            compare(sent(t), ["pause", "leaveLive"])
        }

        function test_nothing_moves_between_the_states() {
            var t = open(nowMaker, { width: 420, height: 740 }, { status: status() })
            var play = find(t, "play")
            var y = play.mapToItem(t.item, 0, 0).y
            var why = "the station does not answer in time"
            ;["connecting", "buffering", "retrying", "failed"].forEach(function (state) {
                t.app.status = status({ state: state, why: why })
                waitForRendering(t.item)
                fuzzyCompare(play.mapToItem(t.item, 0, 0).y, y, 1, state)
            })
        }

        function test_a_failed_station_can_be_tried_again() {
            var t = open(nowMaker, { width: 420, height: 740 },
                         { status: status({ state: "failed", why: "klang cannot play this kind of station" }) })
            compare(find(t, "leaveLive").text, t2("Sender beenden", "Stop the station"))
            mouseClick(find(t, "retry"))
            compare(sent(t), ["resume"])
        }

        function test_the_library_s_song_gets_heart_and_queue() {
            var song = { id: "s", title: "Song", artist: "Ada", duration: 9 }
            var t = open(nowMaker, { width: 420, height: 740 }, { status: status({ title: "Ada - Song", song: song }) })
            mouseClick(find(t, "heart"))
            mouseClick(find(t, "add"))
            compare(sent(t), ["star song s", "queueAdd [\"s\"] end"])
        }

        function test_no_sleep_until_the_song_ends() {
            compare(Commands.sleeps(true).filter(function (s) { return s.kind === "song" }).length, 0)
            compare(Commands.sleeps(false).filter(function (s) { return s.kind === "song" }).length, 1)
            var t = open(nowMaker, { width: 420, height: 740 }, { status: status() })
            mouseClick(find(t, "sleep"))
            var menu = find(t, "sleepMenu")
            tryCompare(menu, "opened", true)
            verify(findChild(menu.contentItem, "sleep15"))
            verify(!findChild(menu.contentItem, "sleepSong"))
            menu.close()
        }

        function test_the_palette_offers_the_radios() {
            var ids = Commands.commands({ radios: radios, live: true }, "de").map(function (c) { return c.id })
            verify(ids.indexOf("live:r2") >= 0)
            ;["skip", "back", "shuffle", "repeat:all", "sleep:song:0"].forEach(function (id) {
                verify(ids.indexOf(id) < 0, id)
            })
        }

        function test_the_miniplayer_shows_the_station() {
            var t = open(miniMaker, {}, { status: status(), queue: waiting() })
            verify(!find(t, "nothing").visible)
            ;["cover", "play", "leaveLive", "airState", "seek"].forEach(function (name) {
                verify(find(t, name).visible, name)
            })
            ;["seek", "back", "skip"].forEach(function (name) { verify(!find(t, name).enabled, name) })
            wait(700)
            verify(t.item.on, "still there after the gap between songs")
            mouseClick(find(t, "leaveLive"))
            compare(sent(t), ["leaveLive"])
        }

        function test_a_mode_says_that_there_is_no_song() {
            var t = open(barMaker, { width: 700, height: 500 }, { status: status() })
            var notice = find(t, "radioNotice")
            tryCompare(notice, "visible", true)
            verify(notice.text.indexOf("Welle Eins") >= 0)
            t.app.status = "{}"
            tryCompare(notice, "visible", false)
        }
    }
}
