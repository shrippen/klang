import QtQuick
import QtTest
import "../lang.js" as Lang
import "../diary.js" as Days

// "Listening history": the days asked for, the rows of the answer, opening a run, playing from a
// song, each state in which the server cannot tell, and the ways there.
Item {
    id: root
    width: 1100
    height: 760

    TestCase {
        name: "Diary"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../Diary.qml"))
        property Component pagesMaker: Qt.createComponent(Qt.resolvedUrl("../LookBack.qml"))

        readonly property var today: Days.spans(new Date())[0]

        function song(id, at) {
            return { id: id, title: "Title " + id, artist: "Ada", albumId: "x", album: "Album x", cover: null,
                     duration: 100, at: today[0] + at }
        }
        // Newest first: a song, a radio of two, an album of three.
        function answer() {
            return JSON.stringify({
                missing: null,
                days: [{ from: today[0], runs: [
                    { kind: "song", songs: [song("f", 6000)] },
                    { kind: "radio", songs: [song("d", 4000), song("e", 4100)] },
                    { kind: "album", songs: [song("a", 1000), song("b", 1100), song("c", 1200)] }
                ] }]
            })
        }

        function opened(data, outcome) {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(viewMaker, root, { app: app, width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            app.diary = data === undefined ? answer() : data
            app.end("diary", outcome || "ok")
            wait(50)
            return { app: app, view: view }
        }
        function part(t, name) {
            var item = findChild(t.view, name)
            verify(item, name)
            return item
        }
        function played(app) {
            var calls = app.calls.filter(function (c) { return c.kind === "playFrom" })
            var args = calls[calls.length - 1].args
            return [JSON.parse(args[0]), args[1]]
        }

        function test_ninety_days_are_asked_newest_first() {
            var spans = Days.spans(new Date(2026, 2, 30, 12))
            compare(spans.length, 90)
            var secs = function (month, day) { return new Date(2026, month, day).getTime() / 1000 }
            compare(spans[0], [secs(2, 30), secs(2, 31)])
            // Across the change to summer time a day is still from midnight to midnight.
            compare(spans[1], [secs(2, 29), secs(2, 30)])
            compare(spans[89], [secs(0, 0), secs(0, 1)])

            var t = opened()
            var asked = t.app.calls.filter(function (c) { return c.kind === "diary" })
            compare(JSON.parse(asked[0].args[0]).length, 90)
        }

        function test_days_are_named() {
            var now = new Date(2026, 11, 30, 15)
            var spans = Days.spans(now)
            var locale = Qt.locale("de_DE")
            compare(Days.dayName(spans[0][0], now, locale, true), "Heute")
            compare(Days.dayName(spans[1][0], now, locale, false), "Yesterday")
            compare(Days.dayName(spans[2][0], now, locale, true), "Montag, 28. Dezember")
        }

        function test_runs_open_and_close() {
            var t = opened()
            var list = part(t, "diaryList")
            compare(list.count, 3)
            verify(findChild(t.view, "song 0.0.0"))

            var head = part(t, "run 0.2")
            compare(head.text, "Album x")
            mouseClick(head, 40, head.height / 2)
            compare(list.count, 6)
            tryVerify(function () { return !!findChild(t.view, "song 0.2.0") })
            mouseClick(part(t, "run 0.2"), 40, 10)
            compare(list.count, 3)
        }

        function test_radio_is_called_radio() {
            var t = opened()
            compare(part(t, "run 0.1").text, "Radio")
            compare(part(t, "run 0.1").subtitle, "2 " + Lang.t("Songs", "songs"))
        }

        function test_a_tap_plays_the_day_from_there() {
            var t = opened()
            mouseClick(part(t, "run 0.2"), 40, 10)
            tryVerify(function () { return !!findChild(t.view, "song 0.2.1") })
            mouseClick(part(t, "song 0.2.1"), 40, 10)
            // The day as heard: the album, then the radio, then the song.
            compare(played(t.app), [["a", "b", "c", "d", "e", "f"], 1])
        }

        function test_a_tap_plays_one_where_that_is_set() {
            var t = opened()
            t.app.settings = JSON.stringify({ "tap-plays-one": true })
            mouseClick(part(t, "song 0.0.0"), 40, 10)
            compare(played(t.app), [["f"], 0])
        }

        // The setting is about a tap on a song; a button to play takes the list.
        function test_the_run_button_plays_on_also_with_tap_plays_one() {
            var t = opened()
            t.app.settings = JSON.stringify({ "tap-plays-one": true })
            mouseClick(findChild(part(t, "run 0.2"), "playRun"))
            compare(played(t.app), [["a", "b", "c", "d", "e", "f"], 0])
        }

        function test_the_keys_walk_and_open() {
            var t = opened()
            var first = part(t, "song 0.0.0")
            first.forceActiveFocus()
            keyClick(Qt.Key_Down)
            var head = part(t, "run 0.1")
            tryVerify(function () { return head.activeFocus })
            compare(head.Accessible.name, "Radio")
            keyClick(Qt.Key_Return)
            compare(part(t, "diaryList").count, 5)
        }

        function without(why, detail) {
            return opened(JSON.stringify({ days: [], missing: { why: why, detail: detail } }), "empty")
        }

        function test_an_old_server_is_named() {
            var t = without("tooOld", "")
            verify(part(t, "missing").visible)
            verify(part(t, "missing").text.indexOf("0.64") > 0)
            verify(!part(t, "signInAnyway").visible)
            verify(!part(t, "load").visible)
            verify(!part(t, "diaryList").visible)
            verify(!part(opened(), "missing").visible)
        }

        function test_http_asks_as_the_rules_do() {
            var t = without("plain", "http://navi.lan")
            verify(part(t, "missing").text.indexOf("http://navi.lan") > 0)
            mouseClick(part(t, "signInAnyway"))
            var set = t.app.calls.filter(function (c) { return c.kind === "setSetting" })
            compare(set[0].args, ["navidrome.plain-login", JSON.stringify("http://navi.lan")])
            compare(t.app.count("diary"), 2)
            verify(!part(t, "missing").visible, "while it loads anew")
        }

        function test_a_server_not_reached_says_why_and_asks_again() {
            var t = opened(answer(), "failed")
            compare(part(t, "load").shown, "failed")
            verify(part(t, "load").visible)
            verify(!part(t, "diaryList").visible)
            mouseClick(part(t, "retry"))
            compare(t.app.count("diary"), 2)
        }

        function test_empty_says_that_it_may_be_switched_off() {
            var t = opened('{"days":[],"missing":null}', "empty")
            compare(part(t, "load").shown, "empty")
            verify(part(t, "load").visible)
            verify(part(t, "load").emptyText !== "")
            verify(!part(t, "retry").visible)
            verify(!part(t, "missing").visible)
            verify(!part(t, "diaryList").visible)
        }

        // Forty songs: more than the page holds.
        function long(more) {
            var runs = []
            for (var i = 0; i < 40; i++) {
                runs.push({ kind: "song", songs: [song("s" + i, 4000 - i * 10)] })
            }
            return JSON.stringify(Object.assign({ missing: null, days: [{ from: today[0], runs: runs }] }, more || {}))
        }

        function test_coming_back_loads_anew_where_it_was() {
            var t = opened(long())
            var list = part(t, "diaryList")
            list.contentY = list.originY + 300
            t.view.visible = false
            t.view.visible = true
            compare(t.app.count("diary"), 2)
            verify(list.visible, "the old list stays while it loads")
            verify(!part(t, "load").visible)
            t.app.end("diary", "ok")
            tryVerify(function () { return Math.abs(list.contentY - list.originY - 300) < 1 })
        }

        function test_another_server_loads_anew() {
            var t = opened()
            t.app.connection = '{"navidrome":{"state":"checking"}}'
            verify(!part(t, "diaryList").visible, "not the old server's list")
            compare(part(t, "diaryList").count, 0)
            t.app.connection = '{"navidrome":{"state":"ok"}}'
            compare(t.app.count("diary"), 2)
        }

        function test_songs_that_did_not_come_are_told() {
            var data = JSON.parse(answer())
            data.unread = 2
            data.gone = 1
            var t = opened(JSON.stringify(data))
            verify(part(t, "diaryList").visible)
            verify(part(t, "unread").visible)
            verify(part(t, "unread").text.indexOf("2") === 0)
            verify(part(t, "gone").visible)
            verify(part(t, "gone").text.indexOf("1") === 0)
            mouseClick(part(t, "retryUnread"))
            compare(t.app.count("diary"), 2)

            var whole = opened()
            verify(!part(whole, "unread").visible)
            verify(!part(whole, "gone").visible)
        }

        function test_only_gone_songs_are_not_nothing_heard() {
            var t = opened('{"days":[],"missing":null,"unread":0,"gone":3}', "empty")
            verify(part(t, "gone").visible)
            compare(part(t, "load").emptyText, "")
            verify(part(t, "load").emptyTitle.indexOf(Lang.t("gehört", "heard")) < 0)
        }

        function test_a_failure_is_not_called_out_of_reach() {
            var t = opened(answer(), "failed")
            verify(part(t, "load").failedTitle.indexOf(Lang.t("erreichbar", "reached")) < 0)
        }

        function test_looking_back_leads_there() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(pagesMaker, root, { app: app, width: root.width, height: root.height })
            var wanted = 0
            view.diaryWanted.connect(function () { wanted++ })
            mouseClick(findChild(view, "diary"))
            compare(wanted, 1)
        }
    }
}
