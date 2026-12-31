import QtQuick
import QtTest
import "../troubles.js" as Troubles
import ".."
import "../lang.js" as Lang
import "../comingqueue.js" as Coming
import "../Kante"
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
        function arg(name, fallback) { return fallback }
    }

    TestCase {
        name: "OnAir"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component tabMaker: Qt.createComponent(Qt.resolvedUrl("../StationsTab.qml"))
        property Component nowMaker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component miniMaker: Qt.createComponent(Qt.resolvedUrl("../MiniPlayer.qml"))
        property Component troubleMaker: Qt.createComponent(Qt.resolvedUrl("../TroubleMessage.qml"))
        property Component noticeMaker: Qt.createComponent(Qt.resolvedUrl("../RadioNotice.qml"))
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
                .filter(function (c) { return !/^(cover|load|watch|unwatch)/.test(c) && c !== "radios" && c !== "stations" && c !== "kept" })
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
            compare(line.text, t2("Sender wird geladen …", "Tuning …"))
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
            // With the sound path's badge, which must take no height.
            var told = JSON.parse(status({ state: row.state, why: why }))
            told.path = { origin: "radio", changes: ["limiter"], transfer: { format: "original", kbps: 0 },
                          file: { codec: "MP3", samples: "lossy", bits: null, channels: 2, rate: 44100 } }
            var fake = createTemporaryObject(fakeMaker, root, { status: JSON.stringify(told),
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

        // ---- review round 1 of PR 255 ----------------------------------------------------

        function test_no_place_in_a_song_comes_from_a_station() {
            var queue = { playing: 1, waits: 12, entries: [{ key: 1, broken: false, song: { id: "a", duration: 90 } }] }
            var heard = Coming.heard({ song: null, position: 65, onAir: { state: "playing" } }, queue)
            compare([heard.position, heard.length, heard.listened], [12, 90, 65])
        }

        function test_a_failure_stays_while_another_station_is_on() {
            var t = tab(420, { status: status() })
            var line = find(t, "radioFailure")
            mouseClick(rows(t)[1])
            t.app.end("tuneLive", "failed", "no such internet radio")
            tryCompare(line, "visible", true)
            t.app.status = status({}, { position: 66 })
            wait(20)
            verify(line.visible, "gone with the next status")
            // Another one gets going: over.
            t.app.status = status({ id: "r9" })
            tryCompare(line, "visible", false)
        }

        function test_the_list_says_that_a_station_is_on_its_way() {
            var t = tab(420)
            var line = find(t, "radioFailure")
            mouseClick(rows(t)[0])
            tryCompare(line, "visible", true)
            compare(line.text, t2("Sender wird geladen …", "Tuning …"))
            t.app.end("tuneLive", "ok")
            tryCompare(line, "visible", false)
        }

        function test_no_raw_reason_in_the_warning() {
            compare(Radio.told("no such internet radio", true, ""), "den Sender gibt es nicht mehr")
            compare(Radio.told("Welle Eins: decoder: bad frame", true, "Welle Eins"),
                    "Welle Eins: der Ton lässt sich nicht abspielen")
            // Not a station's: as it is.
            compare(Radio.told("Song: decoder: bad frame", true, "Welle Eins"), "Song: decoder: bad frame")
        }

        // The English reasons as they are written where they come from.
        function text(path) {
            var request = new XMLHttpRequest()
            request.open("GET", Qt.resolvedUrl("../../../" + path), false)
            request.send()
            verify(request.responseText.length > 0, path)
            return request.responseText
        }
        function test_every_reason_of_a_station_is_translated() {
            var said = []
            var live = text("live/src/lib.rs")
            var written = /(?:f\.write_str\(|write!\(f, )"([^"]+)"/g
            var hit
            while ((hit = written.exec(live)) !== null) {
                said.push(hit[1].replace("{status}", "503"))
            }
            verify(said.length >= 8, said.join("; "))
            said.push(/const KEEPS_BREAKING: &str = "([^"]+)"/.exec(text("player/src/core/live.rs"))[1])
            said.push(/ok_or_else\(\|\| "([^"]+)"/.exec(text("daemon/src/core/on_air.rs"))[1])
            said.forEach(function (why) {
                verify(Radio.loadReason(why, true) !== why, "not translated: " + why)
            })
        }

        function test_the_he_aac_warning_is_translated() {
            var written = /const NO_SBR: &str = "((?:[^"\\]|\\[\s\S])+)"/.exec(text("player/src/runner.rs"))[1]
            var said = written.replace(/\\\n\s*/g, "")
            var message = createTemporaryObject(troubleMaker, root, { app: null })
            verify(message, troubleMaker.errorString())
            var german = message.told(said, true)
            verify(german !== said && german.indexOf("HE-AAC") === 0, "not translated: " + said)
            compare(message.told(said, false), said)
        }

        // Window and player of two versions: the window says which way out.
        function test_the_version_sentences_are_translated() {
            var source = text("ui/src/app/wired.rs")
            var message = createTemporaryObject(troubleMaker, root, { app: null })
            verify(message, troubleMaker.errorString())
            var names = ["NEWER_SERVICE", "OLDER_SERVICE"]
            for (var i = 0; i < names.length; i++) {
                var written = new RegExp("const " + names[i] + ': &str = "((?:[^"\\\\]|\\\\[\\s\\S])+)"').exec(source)[1]
                var said = written.replace(/\\\n\s*/g, "")
                verify(message.told(said, true) !== said, "not translated: " + said)
                compare(message.told(said, false), said)
                // Without the panel symbol, the process is the way out.
                verify(said.indexOf("the process klangd") >= 0, said)
                // What `LoadState`, Haut and Theke word it with.
                compare(Troubles.told(said, "", true), message.told(said, true))
            }
        }

        // The window's end of the wire: its player is gone or silent.
        function test_the_link_sentences_are_translated() {
            var source = text("ui/src/link.rs")
            var message = createTemporaryObject(troubleMaker, root, { app: null })
            verify(message, troubleMaker.errorString())
            var names = ["GONE", "SILENT"]
            for (var i = 0; i < names.length; i++) {
                var said = new RegExp("const " + names[i] + ': &str = "([^"]+)"').exec(source)[1]
                verify(message.told(said, true) !== said, "not translated: " + said)
                compare(message.told(said, false), said)
                compare(Troubles.told(said, "", true), message.told(said, true))
            }
            // `Link::dead` appends the reason.
            var gone = /const GONE: &str = "([^"]+)"/.exec(source)[1]
            var dead = gone + ": klangd did not answer"
            compare(message.told(dead, true), message.told(gone, true) + ": klangd did not answer")
            compare(message.told(dead, false), dead)
        }

        // Kirigami's bars guess the format: a name in them must not be carried out.
        function test_a_name_in_a_bar_is_no_markup() {
            var name = "<b>Nord</b>"
            var app = createTemporaryObject(fakeMaker, root)
            var message = createTemporaryObject(troubleMaker, root, { app: app })
            app.trouble = name + ": Navidrome does not have that item"
            var notice = createTemporaryObject(noticeMaker, root, { air: { id: "r-1", name: name } })
            var bars = [message, notice]
            for (var i = 0; i < bars.length; i++) {
                verify(bars[i].text.indexOf("Nord") > 0, bars[i].text)
                verify(bars[i].text.indexOf("<b>") < 0, bars[i].text)
            }
        }

        // As large as on main, where the dial has the whole tab's height.
        function test_the_dial_does_not_shrink_on_a_low_window_data() {
            return [{ tag: "low", width: 444, height: 500, radios: true },
                    { tag: "lower", width: 444, height: 420, radios: true },
                    { tag: "low, none", width: 444, height: 500, radios: false },
                    { tag: "wide, none", width: 820, height: 700, radios: false }]
        }
        function test_the_dial_does_not_shrink_on_a_low_window(row) {
            var t = open(tabMaker, { width: row.width, height: row.height })
            t.app.stations = JSON.stringify([{ id: "mixed" }, { id: "loved" }, { id: "new" }])
            t.app.end("stations", "ok")
            if (row.radios) {
                t.app.radios = JSON.stringify(radios)
            }
            t.app.end("radios", row.radios ? "ok" : "empty")
            var dial = find(t, "dial")
            var asOnMain = Math.min(row.width - 2 * KanteStyle.unit(8), KanteStyle.unit(380), row.height - KanteStyle.unit(120))
            tryCompare(dial, "width", asOnMain)
            if (!row.radios) {
                fuzzyCompare(dial.mapToItem(t.item, dial.width / 2, 0).x, row.width / 2, 1)
                return
            }
            var scroll = find(t, "tabScroll")
            verify(scroll.contentHeight > scroll.height, "nothing to scroll: " + scroll.contentHeight)
            rows(t)[1].forceActiveFocus()
            tryVerify(function () { return inside(rows(t)[1], t.item) }, 2000, "the row with the focus is out of sight")
        }

        function test_the_notice_comes_once_per_station() {
            var page = function (id) {
                return findChild(open(barMaker, { width: 700, height: 500 }, { status: status({ id: id }) }).item, "radioNotice")
            }
            var first = page("once-a")
            tryCompare(first, "visible", true)
            // Stood long enough to be read.
            first.standMs = 50
            wait(150)
            compare(page("once-a").visible, false)
            tryCompare(page("once-b"), "visible", true)
        }

        property Component deckMaker: Qt.createComponent(Qt.resolvedUrl("../modes/Deck.qml"))
        function test_the_notice_covers_no_input() {
            var t = open(deckMaker, { width: 800, height: 600, window: shell }, { status: status({ id: "deck" }) })
            var notice = findChild(t.item, "radioNotice")
            var input = findChild(t.item, "deckInput")
            tryCompare(notice, "visible", true)
            wait(100)
            var bottom = input.mapToItem(root, 0, input.height).y
            var top = notice.mapToItem(root, 0, 0).y
            verify(bottom <= top, "input to " + bottom + ", notice from " + top)
        }

        // ---- review round 2 of PR 255 ----------------------------------------------------

        function many(width, height) {
            var t = open(tabMaker, { width: width, height: height })
            t.app.stations = JSON.stringify([{ id: "mixed" }, { id: "loved" }, { id: "new" }])
            t.app.end("stations", "ok")
            var forty = []
            for (var i = 0; i < 40; i++) {
                forty.push({ id: "m" + i, name: "Station " + i, cover: null })
            }
            t.app.radios = JSON.stringify(forty)
            t.app.end("radios", "ok")
            waitForRendering(t.item)
            wait(100)
            return t
        }
        function wheel(item, x, y) {
            for (var i = 0; i < 4; i++) {
                mouseWheel(item, x, y, 0, -120)
                wait(30)
            }
        }

        function test_the_wheel_over_the_list_under_the_dial_scrolls_the_tab() {
            var t = many(680, 700)
            var scroll = find(t, "tabScroll")
            var at = find(t, "radios").mapToItem(t.item, 100, 0)
            wheel(t.item, at.x, Math.min(at.y + 60, 690))
            tryVerify(function () { return scroll.contentY > 0 }, 2000, "the tab stays at " + scroll.contentY)
        }

        // Scrolled back up, the dial comes under the pointer: it must not tune.
        function test_the_wheel_never_turns_a_dial_that_scrolls_along() {
            var t = many(680, 700)
            var scroll = find(t, "tabScroll")
            var dial = find(t, "dial")
            scroll.contentY = 300
            var calls = t.app.calls.length
            for (var i = 0; i < 12; i++) {
                mouseWheel(t.item, 340, 350, 0, 120)
                wait(30)
            }
            tryCompare(scroll, "contentY", 0)
            wait(dial.restMs + 100)
            compare(t.app.calls.slice(calls), [])
        }

        function test_the_wheel_over_the_list_beside_the_dial_scrolls_the_list() {
            var t = many(820, 700)
            var list = find(t, "radios")
            var before = list.contentY
            wheel(list, 100, 200)
            tryVerify(function () { return list.contentY > before }, 2000, "the list stays")
            compare(find(t, "tabScroll").contentY, 0)
        }

        function swipe(t, item, x, y, dx, dy) {
            var touch = touchEvent(t.item)
            var from = item.mapToItem(t.item, x, y)
            touch.press(0, t.item, from.x, from.y).commit()
            for (var i = 1; i <= 10; i++) {
                wait(16)
                touch.move(0, t.item, from.x + dx * i / 10, from.y + dy * i / 10).commit()
            }
            touch.release(0, t.item, from.x + dx, from.y + dy).commit()
            wait(100)
        }

        function test_a_finger_scrolls_the_tab_but_not_while_it_turns_the_dial() {
            var t = many(460, 700)
            var scroll = find(t, "tabScroll")
            var dial = find(t, "dial")
            swipe(t, dial, dial.width - 30, dial.height / 2, 0, -150)
            compare(scroll.contentY, 0, "the dial pulled the tab along")
            var at = find(t, "radios").mapToItem(t.item, 100, 0)
            swipe(t, t.item, at.x, 660, 0, -300)
            tryVerify(function () { return scroll.contentY > 0 }, 2000, "no swipe")
        }

        function test_the_dial_with_the_focus_comes_into_sight() {
            var t = many(460, 700)
            var scroll = find(t, "tabScroll")
            var dial = find(t, "dial")
            scroll.contentY = scroll.contentHeight - scroll.height
            wait(50)
            verify(!inside(dial, t.item))
            dial.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(function () { return dial.mapToItem(t.item, 0, 0).y >= -1 }, 2000,
                      "at " + dial.mapToItem(t.item, 0, 0).y)
        }

        function modeNotice(id) {
            var t = open(barMaker, { width: 700, height: 500 }, { status: status({ id: id }) })
            var notice = findChild(t.item, "radioNotice")
            tryCompare(notice, "visible", true)
            return { app: t.app, notice: notice }
        }

        function test_a_notice_nobody_could_read_comes_again() {
            var first = modeNotice("short")
            first.app.status = "{}"
            tryCompare(first.notice, "visible", false)
            modeNotice("short")
        }

        function test_a_closed_notice_does_not_come_again() {
            modeNotice("closed").notice.visible = false
            var again = open(barMaker, { width: 700, height: 500 }, { status: status({ id: "closed" }) })
            wait(50)
            verify(!findChild(again.item, "radioNotice").visible)
        }

        function test_the_states_of_a_station_in_words() {
            var said = function (state) { return Radio.is({ state: state }, true) }
            compare(["playing", "buffering", "connecting", "retrying", "paused", "failed"].map(said),
                    ["läuft", "läuft", "verbindet sich", "verbindet sich", "ist angehalten", "ist ausgefallen"])
        }

        function test_the_warning_stays_translated_after_another_station() {
            compare(Radio.told("Alt: decoder: bad", true, "Alt"), "Alt: der Ton lässt sich nicht abspielen")
            compare(Radio.told("Alt: decoder: bad", true, "Neu"), "Alt: der Ton lässt sich nicht abspielen")
            // One name begins another.
            Radio.told("", true, "Alt: Zwei")
            compare(Radio.told("Alt: Zwei: decoder: bad", true, "Neu"), "Alt: Zwei: der Ton lässt sich nicht abspielen")
        }

        function test_the_deck_shows_no_play_sign_for_a_failed_station() {
            var t = open(deckMaker, { width: 800, height: 600, window: shell }, { status: status({ state: "failed" }) })
            verify(t.item.radioLine().indexOf("▶") < 0, t.item.radioLine())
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
            ;["seek", "back", "skip", "shuffle", "repeat"].forEach(function (name) {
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
            var t = open(barMaker, { width: 700, height: 500 }, { status: status({ id: "said" }) })
            var notice = find(t, "radioNotice")
            tryCompare(notice, "visible", true)
            verify(notice.text.indexOf("Welle Eins") >= 0)
            t.app.status = "{}"
            tryCompare(notice, "visible", false)
        }
    }
}
