import QtQuick
import QtTest

// The player's modes tab while an internet radio is on: two groups, by what opening does.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "ModesTab"
        host: root

        function station(state) {
            return JSON.stringify({ song: null, paused: state === "paused",
                                    onAir: { id: "r", name: "R", state: state, title: "", why: "" } })
        }
        readonly property string silent: JSON.stringify({ song: null, paused: false })

        // The player on its modes tab, `width` wide.
        function open(status, width, settings) {
            var t = start("jetzt", { width: width || 460, height: 560 },
                          { status: status, settings: JSON.stringify(settings || { ambience: true }) })
            arrive(t, "jetzt")
            page(t).tab = 4
            tryVerify(function () { t.tab = findChild(page(t), "modes"); return t.tab !== null && t.tab.width > 0 })
            t.tab.forceLayout()
            return t
        }
        // The mode ids and headings in the order shown.
        function shown(t) {
            var plays = findChild(t.tab, "stationPlaysOn")
            var stops = findChild(t.tab, "stationInterrupted")
            var out = []
            for (var i = 0; i < t.tab.model.length; i++) {
                var y = Math.floor(i / t.tab.columns) * t.tab.cellHeight
                if (i % t.tab.columns === 0 && plays && plays.visible && plays.y === y) {
                    out.push("plays on")
                }
                if (i % t.tab.columns === 0 && stops && stops.visible && stops.y === y) {
                    out.push("interrupts")
                }
                if (t.tab.model[i].id) {
                    out.push(t.tab.model[i].id)
                }
            }
            return out
        }
        function modes() { return listed() }
        function ids(wanted) {
            return modes().filter(wanted).map(function (m) { return m.id })
        }
        function split() {
            return ["plays on"].concat(ids(function (m) { return m.opens === "queue" }),
                                       ["interrupts"], ids(function (m) { return m.opens !== "queue" }))
        }
        function all() { return ids(function () { return true }) }

        function test_without_a_station_one_list() {
            var t = open(silent)
            compare(shown(t), all())
            compare(t.tab.count, all().length)
        }

        function test_the_groups_say_what_opening_does_data() {
            var stops = ["interrupts"].concat(all())
            return [{ tag: "playing", state: "playing", want: split() },
                    { tag: "buffering", state: "buffering", want: split() },
                    { tag: "connecting", state: "connecting", want: split() },
                    { tag: "retrying", state: "retrying", want: split() },
                    { tag: "paused", state: "paused", want: stops },
                    { tag: "failed", state: "failed", want: stops }]
        }
        function test_the_groups_say_what_opening_does(data) {
            compare(shown(open(station(data.state))), data.want)
        }

        // Without the modes' ambience nothing takes the station's place.
        function test_without_ambience_one_list() {
            compare(shown(open(station("playing"), 460, { ambience: false })), all())
        }

        function test_headings_stand_alone_in_their_row_data() {
            return [{ tag: "narrow", width: 460 }, { tag: "wide", width: 1280 }]
        }
        function test_headings_stand_alone_in_their_row(data) {
            var t = open(station("playing"), data.width)
            compare(shown(t), split())
            var columns = t.tab.columns
            t.tab.model.forEach(function (cell, i) {
                if (cell.heading) {
                    compare(i % columns, 0)
                    for (var j = i; j < i + columns; j++) {
                        verify(!t.tab.model[j].id)
                    }
                }
            })
        }

        function test_a_heading_is_one_and_a_row_names_its_mode() {
            var t = open(station("playing"))
            var heading = findChild(t.tab, "stationPlaysOn")
            compare(heading.Accessible.role, Accessible.Heading)
            compare(findChild(t.tab, "stationInterrupted").Accessible.role, Accessible.Heading)
            var first = modes().filter(function (m) { return m.opens === "queue" })[0]
            compare(row(t.tab, first.id).Accessible.name, row(t.tab, first.id).text)
        }

        function test_the_arrows_pass_the_headings_data() {
            return [{ tag: "narrow", width: 460 }, { tag: "wide", width: 1280 }]
        }
        function test_the_arrows_pass_the_headings(data) {
            var t = open(station("playing"), data.width)
            var order = shown(t).filter(function (id) { return id !== "plays on" && id !== "interrupts" })
            var on = function () {
                var item = t.window.activeFocusItem
                return order.filter(function (id) { return item === row(t.tab, id) })[0]
            }
            row(t.tab, order[0]).forceActiveFocus(Qt.TabFocusReason)
            for (var i = 1; i < order.length; i++) {
                keyClick(Qt.Key_Right)
                compare(t.window.activeFocusItem, row(t.tab, order[i]), order[i])
            }
            for (i = order.length - 2; i >= 0; i--) {
                keyClick(Qt.Key_Left)
                compare(t.window.activeFocusItem, row(t.tab, order[i]), order[i])
            }
            // Down the first column, over the heading, and back.
            var first = modes().filter(function (m) { return m.opens === "queue" }).length
            var last = first - 1 - (first - 1) % t.tab.columns
            row(t.tab, order[last]).forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Down)
            compare(on(), order[first])
            keyClick(Qt.Key_Up)
            compare(on(), order[last])
        }

        function test_a_station_coming_and_going_keeps_the_focus() {
            var t = open(silent)
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            t.app.status = station("playing")
            tryCompare(t.tab, "count", t.tab.model.length)
            verify(shown(t).indexOf("interrupts") >= 0)
            tryVerify(function () { return t.window.activeFocusItem === row(t.tab, "haiku") })
            t.app.status = silent
            tryVerify(function () { return shown(t).indexOf("interrupts") < 0 })
            tryVerify(function () { return t.window.activeFocusItem === row(t.tab, "haiku") })
        }

        function test_the_list_stays_under_the_pointer() {
            var t = open(silent)
            mouseMove(t.tab, 50, 50)
            wait(50)
            t.app.status = station("playing")
            wait(100)
            compare(shown(t), all())
            mouseMove(page(t), 5, 5)
            tryVerify(function () { return shown(t).indexOf("interrupts") >= 0 })
        }

        function test_the_wheel_scrolls_both_groups() {
            var t = open(station("playing"))
            mouseWheel(t.tab, 100, 100, 0, -120)
            tryVerify(function () { return t.tab.contentY > t.tab.originY })
        }

        // The bar's list over a mode stays one list.
        function test_the_bar_lists_one() {
            var t = start("puls")
            arrive(t, "puls")
            t.app.status = station("playing")
            tryVerify(function () { return part(t, "barStrip").y === 0 })
            var popup = part(t, "barList")
            mouseClick(part(t, "barModes"))
            tryCompare(popup, "opened", true)
            var tab = findChild(popup.contentItem, "modes")
            compare(tab.count, all().length)
        }
    }
}
