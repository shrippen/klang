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

        function test_asked_once_a_day_and_connection() {
            var app = createTemporaryObject(fakeMaker, root)
            var start = createTemporaryObject(maker, root, { app: app, width: 360, height: 700 })
            verify(start, maker.errorString())
            app.end("onDay", "empty")
            start.visible = false
            start.visible = true
            compare(app.count("onDay"), 1, "seen again")
            app.connection = '{"navidrome":{"state":"ok"}}'
            compare(app.count("onDay"), 2, "connected anew")
            app.end("onDay", "failed")
            start.visible = false
            start.visible = true
            compare(app.count("onDay"), 3, "a failed one is asked again")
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
            app.onDay = JSON.stringify([year(2025), year(2023)])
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
