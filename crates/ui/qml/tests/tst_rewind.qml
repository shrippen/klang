import QtQuick
import QtTest
import ".."
import "../lang.js" as Lang

// The line of a station held on tape, in "Jetzt" and in the miniplayer.
Item {
    id: root
    width: 900
    height: 800

    TestCase {
        name: "Rewind"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component nowMaker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component miniMaker: Qt.createComponent(Qt.resolvedUrl("../MiniPlayer.qml"))

        readonly property var marks: [{ at: 0, title: "Ada - One" }, { at: 450, title: "Ada - Two" }]

        function t2(de, en) { return Lang.de ? de : en }

        function status(behind, more) {
            var onAir = Object.assign({ id: "r1", name: "Welle Eins", cover: null, homePage: null, state: "playing",
                                        title: "", song: null, why: "", held: 900, behind: behind, marks: marks },
                                      more || {})
            return JSON.stringify({ song: null, position: 65, length: null, paused: onAir.state === "paused",
                                    onAir: onAir })
        }
        function open(maker, width, state) {
            var fake = createTemporaryObject(fakeMaker, root, { status: state })
            verify(fake, fakeMaker.errorString())
            var item = createTemporaryObject(maker, root, { app: fake, width: width, height: 740 })
            verify(item, maker.errorString())
            waitForRendering(item)
            return { app: fake, item: item }
        }
        function find(t, name) {
            var found = findChild(t.item, name)
            verify(found, name)
            return found
        }
        function sought(t) {
            return t.app.calls.filter(function (c) { return c.kind === "seek" }).map(function (c) { return c.args[0] })
        }

        function test_the_line_reaches_from_the_oldest_to_live_data() {
            return [{ tag: "now", maker: nowMaker, width: 900 },
                    { tag: "narrow", maker: nowMaker, width: 360 },
                    { tag: "mini", maker: miniMaker, width: 300 }]
        }

        function test_the_line_reaches_from_the_oldest_to_live(data) {
            var t = open(data.maker, data.width, status(750))
            var seek = find(t, "seek")
            compare([seek.from, seek.to, seek.value], [0, 900, 150])
            verify(seek.enabled)
            compare(seek.opacity, 1)
            compare(find(t, "position").text, "−12:30")
            compare(find(t, "length").text, "Live")
            verify(!find(t, "liveLine").visible)
            compare(seek.Accessible.name, t2("Stelle im Sender, 12:30 hinter live",
                                             "Place in the station, 12:30 behind live"))
            var at = find(t, "position").mapToItem(t.item, 0, 0)
            verify(at.x >= 0 && find(t, "length").mapToItem(t.item, find(t, "length").width, 0).x <= data.width)
        }

        function test_live_shows_no_time_and_the_button_has_nothing_to_do() {
            var t = open(nowMaker, 900, status(0))
            compare(find(t, "position").text, "")
            verify(!find(t, "length").enabled)
            compare(find(t, "seek").value, 900)
            compare(find(t, "seek").Accessible.name, t2("Stelle im Sender, live", "Place in the station, live"))
        }

        function test_arrows_go_back_and_forth() {
            var t = open(nowMaker, 900, status(100))
            var seek = find(t, "seek")
            seek.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Right)
            compare(sought(t), [795, 800])
        }

        function test_live_goes_to_the_end_and_ends_a_pause() {
            var t = open(nowMaker, 900, status(100))
            mouseClick(find(t, "length"))
            compare(sought(t), [900])
            compare(t.app.count("resume"), 0)

            var paused = open(nowMaker, 900, status(100, { state: "paused" }))
            mouseClick(find(paused, "length"))
            compare(sought(paused), [900])
            compare(paused.app.count("resume"), 1)
        }

        function test_the_titles_are_marked_on_the_line() {
            var t = open(nowMaker, 900, status(0))
            var seek = find(t, "seek")
            var found = []
            for (var i = 0; i < 2; i++) {
                found.push(find(t, "mark" + i))
            }
            compare(found.map(function (m) { return m.title }), ["Ada - One", "Ada - Two"])
            var x = function (m) { return m.mapToItem(seek, m.width / 2, 0).x }
            verify(Math.abs(x(found[1]) - seek.width / 2) < seek.width * 0.05, x(found[1]))
            verify(x(found[0]) < x(found[1]))
        }

        // Once the tape is full, every status moves every mark.
        function test_marks_move_without_being_made_anew() {
            var t = open(nowMaker, 900, status(0))
            var second = find(t, "mark1")
            var at = second.x

            t.app.status = status(0, { marks: [{ at: 0, title: "Ada - One" }, { at: 300, title: "Ada - Two" }] })

            tryVerify(function () { return find(t, "mark1").x < at })
            compare(find(t, "mark1"), second)
        }

        function test_without_a_tape_the_line_is_the_plain_live_one() {
            var t = open(nowMaker, 900, status(0, { held: 0, marks: [] }))
            verify(find(t, "liveLine").visible)
            compare(find(t, "seek").opacity, 0)
            compare(find(t, "position").text, "1:05")
        }
    }
}
