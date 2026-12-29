import QtQuick
import QtQuick.Window
import QtTest
import "../lang.js" as Lang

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

        // The ambience off: a queue mode leaves the station alone in every state, the others'
        // scenes still take its place.
        function test_without_ambience_two_groups_data() {
            return [{ tag: "playing", state: "playing" }, { tag: "paused", state: "paused" },
                    { tag: "failed", state: "failed" }]
        }
        function test_without_ambience_two_groups(data) {
            var t = open(station(data.state), 460, { ambience: false })
            compare(shown(t), split())
            // A station that stands does not "play on".
            compare(findChild(t.tab, "stationPlaysOn").text, data.state === "playing"
                ? Lang.t("Sender läuft weiter", "The station plays on") : Lang.t("Behält den Sender", "Keeps the station"))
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

        // Rows stay under the pointer; a heading that no longer holds does not.
        function test_no_heading_stands_wrong_under_the_pointer() {
            var t = open(station("playing"))
            mouseMove(t.tab, 50, 50)
            wait(50)
            var garden = row(t.tab, "garten").mapToItem(t.tab, 0, 0).y
            t.app.status = station("paused")
            wait(100)
            compare(row(t.tab, "garten").mapToItem(t.tab, 0, 0).y, garden)
            verify(!findChild(t.tab, "stationPlaysOn").visible)
            verify(!findChild(t.tab, "stationInterrupted").visible)
            mouseMove(page(t), 5, 5)
            tryVerify(function () { return findChild(t.tab, "stationInterrupted").visible })
            compare(shown(t), ["interrupts"].concat(all()))
        }

        // From every mode: the next row with modes, the same column or that row's last.
        function test_up_and_down_from_every_column_data() {
            return [{ tag: "two", width: 900, columns: 2 }, { tag: "three", width: 1280, columns: 3 }]
        }
        function test_up_and_down_from_every_column(data) {
            var t = open(station("playing"), data.width)
            compare(t.tab.columns, data.columns)
            var cells = t.tab.model
            var across = data.columns
            var want = function (index, way) {
                var column = index % across
                for (var from = index - column + way * across; from >= 0 && from < cells.length; from += way * across) {
                    for (var i = Math.min(from + column, cells.length - 1); i >= from; i--) {
                        if (cells[i].id) {
                            return cells[i].id
                        }
                    }
                }
                return cells[index].id
            }
            cells.forEach(function (cell, index) {
                if (!cell.id) {
                    return
                }
                var keys = [[Qt.Key_Down, 1], [Qt.Key_Up, -1]]
                keys.forEach(function (key) {
                    row(t.tab, cell.id).forceActiveFocus(Qt.TabFocusReason)
                    keyClick(key[0])
                    compare(t.window.activeFocusItem, row(t.tab, want(index, key[1])), cell.id + " " + key[1])
                })
            })
        }

        property Component otherMaker: Component { Window { width: 100; height: 100; visible: true } }

        function test_the_focus_outlives_a_change_behind_another_window() {
            var t = open(station("playing"))
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            var other = createTemporaryObject(otherMaker, null)
            other.requestActivate()
            tryCompare(other, "active", true)
            t.app.status = station("paused")
            tryCompare(findChild(t.tab, "stationPlaysOn"), "visible", false)
            t.window.requestActivate()
            tryCompare(t.window, "active", true)
            tryVerify(function () { return t.window.activeFocusItem === row(t.tab, "haiku") })
        }

        // #224: the palette and the settings give the focus back to the row that had it, also
        // when the station has changed meanwhile and the rows are new.
        function test_the_focus_outlives_a_change_behind_data() {
            return [{ tag: "palette, same station", over: "palette", then: "playing" },
                    { tag: "palette, station paused", over: "palette", then: "paused" },
                    { tag: "settings, same station", over: "settings", then: "playing" },
                    { tag: "settings, station paused", over: "settings", then: "paused" }]
        }
        function test_the_focus_outlives_a_change_behind(data) {
            var t = open(station("playing"))
            var player = page(t)
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            var palette = findChild(player, "palette")
            if (data.over === "palette") {
                keyClick(Qt.Key_K, Qt.ControlModifier)
                tryCompare(palette, "opened", true)
            } else {
                keyClick(Qt.Key_Comma, Qt.ControlModifier)
                settings(t)
            }
            var over = t.window.activeFocusItem
            t.app.status = station(data.then)
            wait(100)
            // The keys stay where they are now.
            compare(t.window.activeFocusItem, over)
            keyClick(Qt.Key_Escape)
            if (data.over === "palette") {
                tryCompare(palette, "visible", false)
            } else {
                tryVerify(function () { return page(t) === player })
            }
            tryVerify(function () { return t.window.activeFocusItem === row(t.tab, "haiku") })
        }

        // A command of the palette that leads elsewhere takes the keys there for good.
        function test_a_change_after_the_palette_led_away_takes_no_focus_data() {
            return [{ tag: "while it is open", early: true }, { tag: "later", early: false }]
        }
        function test_a_change_after_the_palette_led_away_takes_no_focus(data) {
            var t = open(station("playing"))
            var palette = findChild(page(t), "palette")
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryCompare(palette, "opened", true)
            if (data.early) {
                t.app.status = station("paused")
            }
            palette.triggered("tab:search")
            palette.close()
            tryCompare(palette, "visible", false)
            tryVerify(function () { return findChild(page(t), "words").activeFocus })
            var there = t.window.activeFocusItem
            if (!data.early) {
                t.app.status = station("paused")
            }
            wait(100)
            compare(t.window.activeFocusItem, there)
        }

        // Under the palette the list keeps its columns too: rows made anew lose the keys.
        function test_new_columns_under_the_palette_keep_the_focus_data() {
            return [{ tag: "wider", from: 900, to: 1280 }, { tag: "narrower", from: 1280, to: 900 },
                    { tag: "one card", from: 1280, to: 460 }]
        }
        function test_new_columns_under_the_palette_keep_the_focus(data) {
            var t = open(station("playing"), data.from)
            var palette = findChild(page(t), "palette")
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryCompare(palette, "opened", true)
            t.window.width = data.to
            wait(150)
            keyClick(Qt.Key_Escape)
            tryCompare(palette, "visible", false)
            tryVerify(function () { return t.window.activeFocusItem === row(t.tab, "haiku") })
            // Then the columns that fit.
            tryVerify(function () { return t.tab.columns === Math.max(1, Math.floor((t.tab.width - 2 * t.tab.margin) / 220)) })
        }

        // Rows made anew while the keys are elsewhere leave the view where it was.
        function test_a_change_without_the_keys_does_not_scroll() {
            var t = open(station("paused"))
            t.window.height = 300
            wait(50)
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            findChild(page(t), "gear").forceActiveFocus(Qt.TabFocusReason)
            t.tab.positionViewAtBeginning()
            wait(50)
            var at = t.tab.contentY - t.tab.originY
            t.app.status = station("playing")
            wait(200)
            compare(t.tab.contentY - t.tab.originY, at)
        }

        // Keys that went elsewhere stay there.
        function test_a_change_takes_no_focus_from_elsewhere() {
            var t = open(station("playing"))
            row(t.tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            var gear = findChild(page(t), "gear")
            gear.forceActiveFocus(Qt.TabFocusReason)
            compare(t.window.activeFocusItem, gear)
            t.app.status = station("paused")
            wait(100)
            compare(t.window.activeFocusItem, gear)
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
