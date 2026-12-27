import QtQuick
import QtTest
import "../lang.js" as Lang
import "../stations.js" as Stations

// The stations tab and its dial against the fake app: names and groups, turning by every
// means, tuning after the dial rests, "off" when other music plays, and labels that do not
// cover each other on a narrow card.
Item {
    id: root
    width: 380
    height: 760

    TestCase {
        name: "Stations"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../StationsTab.qml"))
        // The dial waits 400 ms before it tunes.
        readonly property int rest: 700

        function t2(de, en) { return Lang.de ? de : en }

        function listed(decades) {
            var list = ["mixed", "loved", "fresh", "dusty"].map(function (id) { return { id: id, kind: "mix", songs: 20 } })
            for (var i = 0; i < decades; i++) {
                list.push({ id: "decade:" + (1930 + 10 * i), kind: "decade", songs: 20 })
            }
            return list.concat(["calm", "awake", "dark", "bright"].map(function (mood) { return { id: "mood:" + mood, kind: "mood" } }))
        }

        function open(props, decades) {
            var app = createTemporaryObject(fakeMaker, root, Object.assign(
                { stations: JSON.stringify(listed(decades === undefined ? 2 : decades)) }, props || {}))
            var tab = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height })
            verify(tab, maker.errorString())
            var dial = findChild(tab, "dial")
            verify(dial)
            if (app.stations !== "[]") {
                tryVerify(function () { return dial.width > 0 })
            }
            return { app: app, tab: tab, dial: dial }
        }

        function tuned(app) {
            return app.calls.filter(function (c) { return c.kind === "tune" }).map(function (c) { return c.args[0] })
        }
        function playing(station) {
            return JSON.stringify({ station: station, song: { id: "s", title: "Lied", artist: "Ada" }, paused: false })
        }

        function test_the_names_and_the_order_of_the_dial() {
            var list = Stations.sorted([
                { id: "mood:dark", kind: "mood" }, { id: "decade:2020", kind: "decade" },
                { id: "dusty", kind: "mix" }, { id: "decade:1990", kind: "decade" }, { id: "mixed", kind: "mix" }])
            compare(list.map(function (s) { return s.id }), ["mixed", "dusty", "decade:1990", "decade:2020", "mood:dark"])
            compare(list.map(function (s) { return s.de }), ["Querbeet", "Lange nicht gehört", "90er", "20er", "Dunkel"])
            compare(list[2].shortDe, "90")
        }

        // 1920 and 2020 must not both be "20er".
        function test_decades_of_two_centuries_keep_their_year() {
            var list = Stations.sorted([{ id: "decade:1920", kind: "decade" }, { id: "decade:2020", kind: "decade" }])
            compare(list.map(function (s) { return s.de }), ["1920er", "2020er"])
            compare(list.map(function (s) { return s.shortDe }), ["1920", "2020"])
        }

        function test_without_stations_the_tab_says_so_and_asks() {
            var t = open({ stations: "[]" })
            compare(t.app.count("stations"), 1)
            t.app.end("stations", "empty")
            compare(findChild(t.tab, "load").phase, "empty")
            verify(!t.dial.visible)
        }

        function test_turning_tunes_only_once_the_dial_rests() {
            var t = open()
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Right)
            compare(tuned(t.app), [])
            compare(t.dial.chosen, 2)
            wait(rest)
            compare(tuned(t.app), ["fresh"])
        }

        function test_the_arrows_stop_at_the_ends_and_home_and_end_jump() {
            var t = open()
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Left)
            compare(t.dial.chosen, listed(2).length - 1, "from off, left is the last")
            keyClick(Qt.Key_Home)
            compare(t.dial.chosen, 0)
            keyClick(Qt.Key_Left)
            compare(t.dial.chosen, 0)
            keyClick(Qt.Key_End)
            compare(t.dial.chosen, listed(2).length - 1)
        }

        function test_one_notch_of_the_wheel_is_one_step() {
            var t = open()
            mouseWheel(t.dial, t.dial.width / 2, t.dial.height / 2, 0, 120)
            compare(t.dial.chosen, 0)
            mouseWheel(t.dial, t.dial.width / 2, t.dial.height / 2, 0, 120)
            compare(t.dial.chosen, 1)
            mouseWheel(t.dial, t.dial.width / 2, t.dial.height / 2, 0, -120)
            compare(t.dial.chosen, 0)
        }

        function test_a_tap_on_a_detent_chooses_it() {
            var t = open()
            var at = t.dial.detent(4)
            mouseClick(t.dial, at.x, at.y)
            compare(t.dial.chosen, 4)
            wait(rest)
            compare(tuned(t.app), ["decade:1930"])
        }

        function test_dragging_round_snaps_and_tunes_where_it_rests() {
            var t = open()
            var from = t.dial.detent(0)
            var to = t.dial.detent(3)
            mousePress(t.dial, from.x, from.y)
            mouseMove(t.dial, t.dial.detent(1).x, t.dial.detent(1).y)
            mouseMove(t.dial, to.x, to.y)
            compare(t.dial.chosen, 3)
            compare(tuned(t.app), [])
            mouseRelease(t.dial, to.x, to.y)
            wait(rest)
            compare(tuned(t.app), ["dusty"])
        }

        function test_other_music_turns_the_dial_off() {
            var t = open({ status: playing("loved") })
            compare(t.dial.chosen, 1)
            t.app.status = playing(null)
            compare(t.dial.chosen, -1)
            wait(rest)
            compare(tuned(t.app), [])
        }

        function test_enter_and_space_play_or_pause_the_station_that_runs() {
            var t = open({ status: playing("loved") })
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(t.app.count("pause"), 1)
            keyClick(Qt.Key_Return)
            compare(t.app.count("pause"), 2)
            compare(tuned(t.app), [])
        }

        function test_enter_tunes_at_once() {
            var t = open()
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Return)
            compare(tuned(t.app), ["mixed"])
            wait(rest)
            compare(tuned(t.app), ["mixed"])
        }

        function test_a_station_that_fails_turns_back() {
            var t = open({ status: playing("loved") })
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            wait(rest)
            t.app.end("tune", "failed", "weg")
            compare(t.dial.chosen, 1)
            verify(findChild(t.tab, "line").text.indexOf("weg") >= 0)
        }

        // The one still loading must not come: the service is told where the dial stands.
        function test_turning_back_while_another_loads_says_so() {
            var t = open({ status: playing("loved") })
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            wait(rest)
            keyClick(Qt.Key_Left)
            wait(rest)
            compare(tuned(t.app), ["fresh", "loved"])
            keyClick(Qt.Key_Return)
            compare(t.app.count("pause"), 0)
            compare(tuned(t.app), ["fresh", "loved", "loved"])
        }

        function test_other_music_while_tuning_is_no_failure() {
            var t = open({ status: playing("loved") })
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            wait(rest)
            t.app.end("tune", "replaced")
            compare(t.dial.chosen, 1)
            // The pointer may stand where another test left it.
            t.dial.hovered = -1
            compare(findChild(t.tab, "line").text, t2("Favoriten und Songs ab vier Sternen", "Favourites and songs rated four or more"))
        }

        function test_a_failure_goes_once_another_station_plays() {
            var t = open({ status: playing("loved") })
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            wait(rest)
            t.app.end("tune", "failed", "weg")
            t.app.status = playing("dusty")
            verify(findChild(t.tab, "line").text.indexOf("weg") < 0)
        }

        function test_a_failure_leaves_a_dial_being_turned_alone() {
            var t = open({ status: playing("loved") })
            t.dial.forceActiveFocus()
            keyClick(Qt.Key_Right)
            wait(rest)
            keyClick(Qt.Key_Right)
            t.app.end("tune", "failed", "weg")
            wait(rest)
            compare(tuned(t.app), ["fresh", "dusty"])
        }

        function test_a_slip_on_the_knob_is_no_turn() {
            var t = open({ status: playing("loved") })
            var x = t.dial.width / 2 + 4
            var y = t.dial.height / 2 + 4
            mousePress(t.dial, x, y)
            mouseMove(t.dial, x + 1, y)
            mouseRelease(t.dial, x + 1, y)
            compare(t.dial.chosen, 1)
            wait(rest)
            compare(tuned(t.app), [])
        }

        function test_the_dial_says_which_station_it_stands_on() {
            var t = open({ status: playing("decade:1940") })
            compare(t.dial.Accessible.role, Accessible.Dial)
            verify(t.dial.Accessible.name.indexOf(t2("40er", "40s")) >= 0, t.dial.Accessible.name)
            compare(findChild(t.tab, "stationName").text, t2("40er", "40s"))
        }

        // The card is 380 px wide at its narrowest; ten decades and the eight others.
        function test_labels_do_not_cover_each_other_data() {
            var rows = []
            for (var i = -1; i < 18; i++) {
                rows.push({ tag: "chosen " + i, chosen: i })
            }
            return rows
        }
        function test_labels_do_not_cover_each_other(data) {
            var t = open({}, 10)
            t.dial.chosen = data.chosen
            var shown = t.dial.labels.filter(function (label) { return label.shown })
            for (var i = 0; i < shown.length; i++) {
                var a = shown[i]
                verify(a.x >= 0 && a.y >= 0 && a.x + a.width <= t.dial.width && a.y + a.height <= t.dial.height,
                       a.text + " leaves the dial")
                for (var j = i + 1; j < shown.length; j++) {
                    var b = shown[j]
                    verify(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y,
                           a.text + " covers " + b.text)
                }
            }
            // The decades all keep their short names, whichever is chosen.
            var decades = t.dial.labels.slice(4, 14)
            var hidden = decades.filter(function (label) { return !label.shown })
            verify(hidden.length <= 2, hidden.length + " decades without a name")
            if (data.chosen >= 0) {
                verify(t.dial.labels[data.chosen].shown, "the chosen one has no name")
            }
        }
    }
}
