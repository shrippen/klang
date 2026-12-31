import QtQuick
import QtTest
import "../lookback.js" as Back

// "On this day": which days are asked for, and the start page's rows.
Item {
    id: root
    width: 360
    height: 700

    TestCase {
        name: "OnDay"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../StartView.qml"))

        function days(spans) {
            return spans.map(function (span) {
                return Back.isoDay(new Date(span[0] * 1000)) + "+" + Math.round((span[1] - span[0]) / 86400)
            })
        }

        function test_the_same_day_of_earlier_years() {
            var spans = days(Back.sameDay(new Date(2026, 11, 30, 23, 59)))
            compare(spans.length, Back.YEARS)
            compare(spans.slice(0, 2).join(), "2025-12-30+1,2024-12-30+1")
        }

        function test_the_29th_of_february_data() {
            return [
                // Only years that had it.
                { tag: "on the day", now: new Date(2028, 1, 29), first: "2024-02-29+1,2020-02-29+1" },
                // The leap days come round in the years without one too.
                { tag: "the 28th of a common year", now: new Date(2027, 1, 28), first: "2026-02-28+1,2025-02-28+1,2024-02-28+2" },
                // A leap year has its own 29th for them.
                { tag: "the 28th of a leap year", now: new Date(2028, 1, 28), first: "2027-02-28+1,2026-02-28+1,2025-02-28+1,2024-02-28+1" }
            ]
        }
        function test_the_29th_of_february(data) {
            var wanted = data.first.split(",")
            compare(days(Back.sameDay(data.now)).slice(0, wanted.length).join(), data.first)
        }

        function say(app, state) {
            app.connection = JSON.stringify({ navidrome: { state: state } })
        }
        function seeAgain(start) {
            start.visible = false
            start.visible = true
        }
        function page() {
            var app = createTemporaryObject(fakeMaker, root)
            var start = createTemporaryObject(maker, root, { app: app, width: 360, height: 700 })
            verify(start, maker.errorString())
            return { app: app, start: start }
        }

        function test_asked_once_a_day_and_connection() {
            var t = page()
            t.app.end("onDay", "empty")
            seeAgain(t.start)
            compare(t.app.count("onDay"), 1, "seen again")
            say(t.app, "checking")
            compare(t.app.count("onDay"), 2, "connected anew")
            say(t.app, "ok")
            compare(t.app.count("onDay"), 2, "still running")
            t.app.end("onDay", "failed")
            seeAgain(t.start)
            compare(t.app.count("onDay"), 3, "a failed one is asked again")
        }

        function test_an_answer_after_ok_counts() {
            var t = page()
            say(t.app, "ok")
            t.app.end("onDay", "empty")
            seeAgain(t.start)
            compare(t.app.count("onDay"), 1)
        }

        function test_failed_while_the_connection_changed_is_asked_again() {
            var t = page()
            say(t.app, "ok")
            t.app.end("onDay", "failed")
            compare(t.app.count("onDay"), 2)
            t.app.end("onDay", "failed")
            compare(t.app.count("onDay"), 2, "not over and over")
        }

        // What may hold more is shown, and asked again when the page is seen again.
        function test_a_partial_answer_is_not_kept_for_the_day() {
            var t = page()
            var day = { from: new Date(2025, 5, 1).getTime() / 1000,
                        albums: [{ id: "al", name: "Eins", artist: "Ada", cover: null }] }
            t.app.onDay = JSON.stringify({ days: [day], partial: true })
            t.app.end("onDay", "ok")
            tryVerify(function () { return findChild(t.start, "onDay0") !== null })
            compare(t.app.count("onDay"), 1, "not over and over")
            seeAgain(t.start)
            compare(t.app.count("onDay"), 2)

            t.app.onDay = JSON.stringify({ days: [], partial: true })
            t.app.end("onDay", "empty")
            compare(t.app.count("onDay"), 2)
            seeAgain(t.start)
            compare(t.app.count("onDay"), 3)

            t.app.onDay = JSON.stringify({ days: [day], partial: false })
            t.app.end("onDay", "ok")
            seeAgain(t.start)
            compare(t.app.count("onDay"), 3, "the day's last word")
        }

        // An answer that may hold more, asked before the connection changed, is asked once
        // again at once.
        function test_a_partial_answer_from_before_a_change() {
            var t = page()
            say(t.app, "ok")
            t.app.onDay = JSON.stringify({ days: [], partial: true })
            var before = t.app.count("onDay")
            t.app.end("onDay", "empty")
            compare(t.app.count("onDay"), before + 1)
            t.app.end("onDay", "empty")
            compare(t.app.count("onDay"), before + 1, "not over and over")
        }

        function test_another_server_while_one_is_asked() {
            var t = page()
            say(t.app, "checking")
            t.app.end("onDay", "ok")
            compare(t.app.count("onDay"), 2)
        }

        function test_the_start_page_names_the_years_and_hides_without() {
            var app = createTemporaryObject(fakeMaker, root)
            var start = createTemporaryObject(maker, root, { app: app, width: 360, height: 700 })
            verify(start, maker.errorString())
            var asked = app.calls.filter(function (c) { return c.kind === "onDay" })
            compare(asked.length, 1)
            compare(JSON.parse(asked[0].args[0]).length, Back.sameDay(new Date()).length)

            app.end("onDay", "empty")
            verify(!findChild(start, "onDay0"), "no section")

            var year = function (y) {
                return { from: new Date(y, 5, 1).getTime() / 1000,
                         albums: [{ id: "al" + y, name: "Eins", artist: "Ada", cover: null }] }
            }
            app.onDay = JSON.stringify({ days: [year(2025), year(2023)], partial: false })
            app.end("onDay", "ok")
            tryVerify(function () { return findChild(start, "onDay1") !== null })
            var first = findChild(start, "onDay0")
            verify(first.visible)
            verify(first.title.indexOf("2025") >= 0, first.title)
            verify(findChild(start, "onDay1").title.indexOf("2023") >= 0)
            // Laid out, so that the click hits what it aims at.
            tryVerify(function () { return findChild(start, "onDay1").y > first.y && first.height > 0 })
            var picked = ""
            start.albumPicked.connect(function (id) { picked = id })
            mouseClick(findChild(first, "pick"))
            compare(picked, "al2025")
        }
    }
}
