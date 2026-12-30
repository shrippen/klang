import QtQuick
import QtCore
import QtTest
import "../kept.js" as KeptJs

// The stations kept: the star on a station, their rows on top of the globe's side card and
// in the tab "Sender".
Item {
    id: root
    width: 1100; height: 700

    ModeCase {
        name: "Kept"
        host: root

        readonly property var places: [
            { id: "n", name: "Nordhafen", country: "DE", kind: "town", lat: 54, lon: 10, stations: 9 },
            { id: "w", name: "Westdorf", country: "DE", kind: "town", lat: 51, lon: 7, stations: 2 }
        ]
        readonly property var harbour: ({ id: "n", stations: [
            { id: "one", name: "Hafenfunk", tags: [], codec: "MP3", bitrate: 128, secure: true },
            { id: "two", name: "Deichwelle", tags: [], codec: "AAC", bitrate: 0, secure: true }
        ] })
        // "one" is kept under an id it had before.
        readonly property var both: [
            { id: "one", ids: ["one", "one-before"], kept: "one-before", name: "Hafenfunk", placeId: "n", place: "Nordhafen", country: "DE", gone: false },
            { id: "lost", ids: ["lost"], kept: "lost", name: "<b>Leuchtturm</b>", placeId: "w", place: "Westdorf", country: "DE", gone: true }
        ]
        property int files: 0
        property Component tabMaker: Qt.createComponent(Qt.resolvedUrl("../StationsTab.qml"))

        function globe(rows, given) {
            files++
            var made = open("Globus", { places: JSON.stringify(places), settings: '{"radio-browser":true}' }, Object.assign({
                vulkan: true,
                width: 1100, height: 700,
                stageFile: Qt.resolvedUrl("FakeGlobe.qml"),
                memoryFile: StandardPaths.writableLocation(StandardPaths.CacheLocation) + "/kept-" + Date.now() + "-" + files + ".conf"
            }, given || {}))
            var loader = findChild(made.page, "stage")
            made.stage = loader ? loader.item : null
            made.app.end("places", "ok")
            made.app.kept = JSON.stringify(rows || [])
            return made
        }

        function panel(made) { return findChild(made.page, "panel") }
        function list(made) { return findChild(made.page, "rows") }
        function row(made, i) {
            list(made).positionViewAtIndex(i, ListView.Contain)
            tryVerify(function () { return list(made).itemAtIndex(i) !== null })
            // Laid out, so that a click hits what it aims at.
            wait(30)
            return list(made).itemAtIndex(i)
        }
        function args(app, kind) {
            return app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args[0] })
        }
        function onPlace(made) {
            made.page.choose("n", "")
            made.app.place = JSON.stringify(harbour)
            made.app.end("place", "ok")
        }
        function find(made) {
            made.page.find()
            tryVerify(function () { return findChild(made.page, "words").activeFocus })
        }

        function test_they_are_asked_for_with_the_places_and_after_the_yes() {
            var made = globe()
            compare(made.app.count("kept"), 1)
            made.app.settings = '{"radio-browser":false}'
            compare(made.app.count("kept"), 2, "as they are without it")
        }

        function test_the_star_on_the_card_keeps_and_drops() {
            var made = globe()
            onPlace(made)
            var star = findChild(findChild(made.page, "card"), "keep")
            mouseClick(star)
            compare(args(made.app, "keepStation"), ["one"])
            made.app.kept = JSON.stringify(both)
            compare(star.text, made.page.t("Gemerkt", "Kept"))
            mouseClick(star)
            compare(args(made.app, "dropStation"), ["one-before"], "by the id it is kept under")
        }

        function test_s_keeps_the_station_on_the_card() {
            var made = globe()
            onPlace(made)
            made.page.forceActiveFocus()
            keyClick(Qt.Key_S)
            compare(args(made.app, "keepStation"), ["one"])
        }

        function test_kept_stations_lead_the_list_and_play() {
            var made = globe(both)
            find(made)
            compare(list(made).count, 4)
            var first = row(made, 0)
            compare(first.text, "Hafenfunk")
            verify(first.subtitle.indexOf(made.page.t("Gemerkt", "Kept")) >= 0, first.subtitle)
            verify(first.subtitle.indexOf("Nordhafen") >= 0, first.subtitle)
            mouseClick(first, 20, first.height / 2)
            compare(args(made.app, "place"), ["n"])
            made.app.place = JSON.stringify(harbour)
            made.app.end("place", "ok")
            compare(args(made.app, "tuneStation"), ["one"])
        }

        function test_one_that_is_gone_says_so_does_not_play_and_leaves_by_its_star() {
            var made = globe(both)
            find(made)
            var gone = row(made, 1)
            compare(gone.text, "<b>Leuchtturm</b>")
            compare(findChild(gone, "listRowText").textFormat, Text.PlainText)
            verify(gone.subtitle.indexOf(made.page.t("Gibt es nicht mehr", "No longer exists")) >= 0, gone.subtitle)
            mouseClick(gone, 20, gone.height / 2)
            compare(args(made.app, "place"), [])
            mouseClick(findChild(gone, "keep"))
            compare(args(made.app, "dropStation"), ["lost"])
        }

        function test_by_the_keys_tab_reaches_the_star_and_s_drops_with_the_focus_kept() {
            var made = globe(both)
            find(made)
            keyClick(Qt.Key_Down)
            verify(row(made, 0).activeFocus)
            keyClick(Qt.Key_Tab)
            verify(findChild(row(made, 0), "keep").activeFocus)
            keyClick(Qt.Key_Down)
            verify(row(made, 1).activeFocus)
            keyClick(Qt.Key_S)
            compare(args(made.app, "dropStation"), ["lost"])
            compare(args(made.app, "keepStation"), [])
            made.app.kept = JSON.stringify([both[0]])
            tryVerify(function () { return list(made).count === 3 && row(made, 1).activeFocus })
        }

        function test_stations_have_a_star_places_none() {
            var made = globe()
            find(made)
            verify(!findChild(row(made, 0), "keep").visible, "a place")
            findChild(made.page, "words").text = "funk"
            tryVerify(function () { return made.app.count("findPlaces") === 1 })
            made.app.placeHits = JSON.stringify({ text: "funk", places: [], stations: [
                Object.assign({ placeId: "n" }, harbour.stations[0]) ] })
            made.app.end("findPlaces", "ok")
            tryVerify(function () { return list(made).count === 1 })
            mouseClick(findChild(row(made, 0), "keep"))
            compare(args(made.app, "keepStation"), ["one"])
            compare(args(made.app, "place"), [], "the star does not play")
        }

        function test_with_none_kept_the_busiest_place_is_first() {
            var made = globe([])
            find(made)
            compare(row(made, 0).text, "Nordhafen")
        }

        function test_without_vulkan_the_list_has_them_and_their_stars() {
            var made = globe(both, { vulkan: false })
            tryVerify(function () { return panel(made).visible })
            compare(row(made, 0).text, "Hafenfunk")
            verify(findChild(row(made, 0), "keep").visible)
        }

        function test_narrow_the_star_lies_on_the_card() {
            var made = globe([], { width: 420 })
            onPlace(made)
            var card = findChild(made.page, "card")
            var star = findChild(card, "keep")
            var at = star.mapToItem(card, 0, 0)
            verify(at.x >= 0 && at.x + star.width <= card.width, at.x + " + " + star.width + " in " + card.width)
        }

        // ---- the tab "Sender" ---------------------------------------------------------------

        function tab(rows, settings, width) {
            var app = createTemporaryObject(fakeMaker, host, { settings: settings || '{"radio-browser":true}' })
            var made = createTemporaryObject(tabMaker, host, { app: app, width: width || 900, height: 600 })
            verify(made, tabMaker.errorString())
            app.kept = JSON.stringify(rows)
            wait(30)
            return { app: app, page: made, kept: findChild(made, "keptList") }
        }
        function kept(t, i) {
            var found = findChild(t.kept, "kept" + i)
            verify(found, "kept" + i)
            return found
        }

        function test_the_tab_hides_the_group_while_nothing_is_kept() {
            var t = tab([])
            verify(!t.kept.visible)
            compare(t.kept.height, 0)
            compare(t.app.count("kept"), 1)
        }

        function test_the_tab_plays_a_kept_station_by_click_and_enter() {
            var t = tab(both)
            verify(t.kept.visible)
            mouseClick(kept(t, 0), 20, kept(t, 0).height / 2)
            compare(args(t.app, "tuneStation"), ["one-before"])
            kept(t, 1).forceActiveFocus()
            keyClick(Qt.Key_Return)
            mouseClick(kept(t, 1), 20, kept(t, 1).height / 2)
            compare(args(t.app, "tuneStation"), ["one-before"], "the gone one does not play")
            verify(kept(t, 1).subtitle.indexOf("Gibt es nicht mehr") >= 0
                   || kept(t, 1).subtitle.indexOf("No longer exists") >= 0, kept(t, 1).subtitle)
            compare(findChild(kept(t, 1), "listRowText").textFormat, Text.PlainText)
        }

        function test_the_tab_without_the_yes_shows_them_with_a_note_and_plays_none() {
            var t = tab(both, '{"radio-browser":false}')
            verify(findChild(t.kept, "keptNote").visible)
            mouseClick(kept(t, 0), 20, kept(t, 0).height / 2)
            compare(args(t.app, "tuneStation"), [])
            mouseClick(findChild(kept(t, 0), "keep"))
            compare(args(t.app, "dropStation"), ["one-before"])
            t.app.settings = '{"radio-browser":true}'
            verify(!findChild(t.kept, "keptNote").visible)
            compare(t.app.count("kept"), 2)
        }

        function test_the_tab_s_drops_and_the_focus_goes_to_the_next() {
            var t = tab(both)
            kept(t, 0).forceActiveFocus()
            keyClick(Qt.Key_S)
            compare(args(t.app, "dropStation"), ["one-before"])
            t.app.kept = JSON.stringify([both[1]])
            tryVerify(function () { var next = findChild(t.kept, "kept0"); return next !== null && next.activeFocus })
        }

        function test_the_tab_narrow_keeps_the_rows_inside_and_above_the_radios() {
            var t = tab(both, "", 420)
            var star = findChild(kept(t, 0), "keep")
            var at = star.mapToItem(t.page, 0, 0)
            verify(at.x >= 0 && at.x + star.width <= t.page.width, String(at.x))
            var radios = findChild(t.page, "radios")
            verify(t.kept.mapToItem(t.page, 0, t.kept.height).y <= radios.mapToItem(t.page, 0, 0).y + 0.5)
        }

        // ---- one station under several ids, held keys, where the keys are ----------------

        // It runs under the id it had when it was tuned.
        function test_the_one_on_is_known_under_any_of_its_ids() {
            var on = JSON.stringify({ onAir: { id: "one-before", station: "one-before", placeId: "n", state: "playing" } })
            var t = tab(both)
            t.app.status = on
            verify(kept(t, 0).selected)
            mouseClick(kept(t, 0), 20, kept(t, 0).height / 2)
            compare(args(t.app, "tuneStation"), [], "pauses or goes on")

            var made = globe(both, {})
            made.app.status = on
            find(made)
            verify(row(made, 0).selected)
            verify(KeptJs.find(both, "one-before") === both[0])
        }

        function test_a_held_s_does_nothing_more() {
            var s = { key: Qt.Key_S, modifiers: Qt.NoModifier, isAutoRepeat: false }
            compare(KeptJs.sKey(s), "act")
            compare(KeptJs.sKey(Object.assign({}, s, { isAutoRepeat: true })), "held")
            compare(KeptJs.sKey(Object.assign({}, s, { modifiers: Qt.ControlModifier })), "")
        }

        function test_the_tab_a_click_on_a_star_takes_no_focus() {
            var t = tab(both)
            var dial = findChild(t.page, "dial")
            t.app.stations = JSON.stringify([{ id: "mixed", kind: "mix", songs: 20 }])
            wait(30)
            dial.forceActiveFocus()
            mouseClick(findChild(kept(t, 0), "keep"))
            compare(args(t.app, "dropStation"), ["one-before"])
            t.app.kept = JSON.stringify([both[1]])
            wait(30)
            verify(dial.activeFocus)
        }

        function test_the_tab_after_the_last_one_the_radios_have_the_focus() {
            var t = tab([both[0]])
            t.app.radios = JSON.stringify([{ id: "r1", name: "Welle Eins", cover: "" }])
            wait(30)
            kept(t, 0).forceActiveFocus()
            keyClick(Qt.Key_S)
            t.app.kept = "[]"
            tryVerify(function () { var radio = findChild(t.page, "radio"); return radio !== null && radio.activeFocus })
        }

        function test_in_the_search_a_click_on_a_star_leaves_the_field_its_focus() {
            var made = globe(both)
            find(made)
            mouseClick(findChild(row(made, 0), "keep"))
            made.app.kept = JSON.stringify([both[1]])
            wait(30)
            verify(findChild(made.page, "words").activeFocus)
        }

        function test_the_list_keeps_its_place_when_only_the_kept_ones_change() {
            var many = []
            for (var i = 0; i < 80; i++) {
                many.push({ id: "p" + i, name: "Ort " + i, country: "DE", kind: "town", lat: 50, lon: 8, stations: 100 - i })
            }
            var made = globe(both)
            made.app.places = JSON.stringify(many)
            find(made)
            var view = list(made)
            view.positionViewAtIndex(50, ListView.Beginning)
            wait(30)
            function top() { return view.itemAt(20, view.contentY + 2).text }
            var before = top()
            made.app.kept = JSON.stringify([both[0]])
            wait(30)
            compare(top(), before)
            made.app.kept = JSON.stringify(both)
            wait(30)
            compare(top(), before)
        }

        function test_a_held_key_on_a_star_is_only_swallowed_where_it_clicks() {
            var held = function (key) { return KeptJs.clicksAgain({ key: key, isAutoRepeat: true }) }
            verify(held(Qt.Key_Space) && held(Qt.Key_Return) && held(Qt.Key_Enter))
            verify(!held(Qt.Key_Tab) && !held(Qt.Key_Down))
            verify(!KeptJs.clicksAgain({ key: Qt.Key_Space, isAutoRepeat: false }))
        }

        // The write failed: nothing was dropped, so the keys stay where they went.
        function test_the_tab_after_a_drop_that_failed_the_focus_does_not_jump() {
            var t = tab(both)
            var dial = findChild(t.page, "dial")
            t.app.stations = JSON.stringify([{ id: "mixed", kind: "mix", songs: 20 }])
            wait(30)
            kept(t, 0).forceActiveFocus()
            keyClick(Qt.Key_S)
            dial.forceActiveFocus()
            t.app.kept = JSON.stringify(both.concat([Object.assign({}, both[1], { id: "new", kept: "new" })]))
            wait(30)
            verify(dial.activeFocus)
        }

        function test_in_the_list_a_drop_that_failed_leaves_no_jump_behind() {
            var made = globe(both)
            find(made)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_S)
            findChild(made.page, "words").forceActiveFocus()
            made.app.kept = JSON.stringify(both.concat([Object.assign({}, both[1], { id: "new", kept: "new" })]))
            wait(30)
            verify(findChild(made.page, "words").activeFocus)
        }

        // The list may be an older one, and "one" by now another station's: the kept id is asked.
        function test_a_row_is_tuned_by_the_id_it_is_kept_under() {
            var t = tab(both)
            mouseClick(kept(t, 0), 20, kept(t, 0).height / 2)
            compare(args(t.app, "tuneStation"), ["one-before"])
        }

        // It runs under the kept id, which the list no longer has for it.
        function test_the_one_on_is_known_by_the_kept_id() {
            var t = tab([Object.assign({}, both[0], { ids: ["one"] })])
            t.app.status = JSON.stringify({ onAir: { id: "one-before", station: "one-before" } })
            verify(kept(t, 0).selected)
            mouseClick(kept(t, 0), 20, kept(t, 0).height / 2)
            compare(args(t.app, "tuneStation"), [])
        }
    }
}
