import QtQuick
import QtCore
import QtTest

// The globe's side card (search, the stations of a place) and the place at random.
Item {
    id: root
    width: 1100; height: 700

    ModeCase {
        name: "GlobusList"
        host: root

        readonly property var places: [
            { id: "n", name: "Nordhafen", country: "DE", kind: "town", lat: 54, lon: 10, stations: 9 },
            { id: "a", name: "Südland", country: "FR", kind: "area", lat: 44, lon: 3, stations: 7 },
            { id: "w", name: "Westdorf", country: "DE", kind: "town", lat: 51, lon: 7, stations: 2 }
        ]
        readonly property var harbour: ({ id: "n", stations: [
            { id: "one", name: "Hafenfunk", tags: [], codec: "MP3", bitrate: 128, secure: true },
            { id: "two", name: "Deichwelle", tags: [], codec: "AAC", bitrate: 0, secure: false }
        ] })
        property int files: 0

        function globe(props, given) {
            files++
            var made = open("Globus", Object.assign({ places: JSON.stringify(places) }, props || {}), Object.assign({
                vulkan: true,
                width: 1100, height: 700,
                stageFile: Qt.resolvedUrl("FakeGlobe.qml"),
                memoryFile: StandardPaths.writableLocation(StandardPaths.CacheLocation) + "/globus-list-" + Date.now() + "-" + files + ".conf"
            }, given || {}))
            var loader = findChild(made.page, "stage")
            made.stage = loader ? loader.item : null
            made.app.end("places", "ok")
            return made
        }

        function panel(made) { return findChild(made.page, "panel") }
        function list(made) { return findChild(made.page, "rows") }
        function last(app, kind) {
            var of = app.calls.filter(function (c) { return c.kind === kind })
            return of[of.length - 1].args[0]
        }
        function row(made, i) {
            list(made).positionViewAtIndex(i, ListView.Contain)
            tryVerify(function () { return list(made).itemAtIndex(i) !== null })
            return list(made).itemAtIndex(i)
        }
        function bring(made, place) {
            made.app.place = JSON.stringify(place || harbour)
            made.app.end("place", "ok")
        }

        function test_slash_ctrl_f_and_the_button_open_it_and_escape_closes() {
            var made = globe()
            made.page.forceActiveFocus()
            verify(!panel(made).visible)
            keyClick(Qt.Key_Slash)
            verify(panel(made).visible)
            tryVerify(function () { return findChild(made.page, "words").activeFocus })
            keyClick(Qt.Key_Escape)
            verify(!panel(made).visible)
            verify(made.page.activeFocus)
            keyClick(Qt.Key_F, Qt.ControlModifier)
            verify(panel(made).visible)
            keyClick(Qt.Key_Escape)
            mouseClick(findChild(made.page, "searchButton"))
            verify(panel(made).visible)
        }

        function test_nothing_typed_lists_the_places_virtually() {
            var many = []
            for (var i = 0; i < 2000; i++) {
                many.push({ id: "p" + i, name: "Ort " + i, country: "DE", kind: "town", lat: 1, lon: 1, stations: 2000 - i })
            }
            var made = globe({ places: JSON.stringify(many) })
            made.page.find()
            compare(list(made).count, 2000)
            compare(row(made, 0).text, "Ort 0")
            verify(list(made).contentItem.children.length < 100)
        }

        function test_typing_asks_once_and_shows_places_then_stations() {
            var made = globe()
            made.page.find()
            var words = findChild(made.page, "words")
            tryVerify(function () { return words.activeFocus })
            keyClick("h")
            keyClick("a")
            keyClick("f")
            compare(made.app.count("findPlaces"), 0, "not at every letter")
            tryVerify(function () { return made.app.count("findPlaces") === 1 })
            compare(last(made.app, "findPlaces"), "haf")
            made.app.placeHits = JSON.stringify({ text: "haf", places: ["n"], stations: [
                { id: "two", name: "<b>Deichwelle</b>", tags: [], codec: "AAC", bitrate: 96, secure: false, placeId: "n" }] })
            made.app.end("findPlaces", "ok")
            compare(list(made).count, 2)
            compare(row(made, 0).text, "Nordhafen")
            compare(row(made, 1).text, "<b>Deichwelle</b>")
            verify(row(made, 1).subtitle.indexOf("Nordhafen · AAC · 96 kbit/s") === 0, row(made, 1).subtitle)
        }

        function test_a_search_that_finds_nothing_says_so() {
            var made = globe()
            made.page.find()
            findChild(made.page, "words").text = "zz"
            tryVerify(function () { return made.app.count("findPlaces") === 1 })
            made.app.placeHits = JSON.stringify({ text: "zz", places: [], stations: [] })
            made.app.end("findPlaces", "empty")
            compare(list(made).count, 0)
            verify(findChild(made.page, "nothing").visible)
        }

        function test_the_list_is_walked_by_keys_and_a_place_flown_to_and_played() {
            var made = globe()
            made.page.find()
            var words = findChild(made.page, "words")
            tryVerify(function () { return words.activeFocus })
            keyClick(Qt.Key_Down)
            tryVerify(function () { return row(made, 0).activeFocus })
            keyClick(Qt.Key_Down)
            tryVerify(function () { return row(made, 1).activeFocus })
            verify(row(made, 1).activeFocusOnTab && !row(made, 0).activeFocusOnTab, "Tab leaves the list")
            compare(row(made, 1).Accessible.name, "Südland, " + made.page.t("ohne genauen Ort", "exact place unknown") + ", 7 " + made.page.t("Sender", "stations"))
            keyClick(Qt.Key_End)
            tryVerify(function () { return row(made, 2).activeFocus })
            keyClick(Qt.Key_Home)
            keyClick(Qt.Key_Up)
            tryVerify(function () { return words.activeFocus })
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(made.stage.calls[made.stage.calls.length - 1], "fly n")
            compare(last(made.app, "place"), "n")
            bring(made)
            compare(last(made.app, "tuneStation"), "one")
            verify(made.stage.calls.indexOf("drag") < 0, "the keys stay with the list")
        }

        function test_a_station_found_plays_that_station() {
            var made = globe()
            made.page.find()
            made.page.choose("n", "two")
            compare(made.stage.calls[made.stage.calls.length - 1], "fly n")
            bring(made)
            compare(made.app.count("tuneStation"), 1)
            compare(last(made.app, "tuneStation"), "two")
        }

        function test_beside_the_globe_when_wide_a_sheet_when_narrow() {
            var wide = globe()
            compare(wide.page.beside, 0)
            wide.page.find()
            verify(wide.page.beside > 0.2 && wide.page.beside < 0.5)
            wide.page.choose("n", "")
            verify(panel(wide).visible)

            var narrow = globe({}, { width: 460, height: 800 })
            narrow.page.find()
            compare(narrow.page.beside, 0)
            narrow.page.choose("n", "")
            verify(!panel(narrow).visible)
        }

        function test_the_card_lists_every_station_of_the_place() {
            var made = globe()
            made.page.choose("n", "")
            bring(made)
            made.app.status = JSON.stringify({ onAir: { id: "live", name: "Hafenfunk", state: "playing", title: "", why: "", station: "one", placeId: "n" } })
            mouseClick(findChild(made.page, "allStations"))
            compare(list(made).count, 2)
            compare(row(made, 0).text, "Hafenfunk")
            compare(row(made, 0).subtitle, "MP3 · 128 kbit/s")
            compare(row(made, 1).subtitle, "AAC · " + made.page.t("unverschlüsselt", "not encrypted"))
            verify(row(made, 0).selected && !row(made, 1).selected)
            mouseClick(row(made, 1))
            compare(last(made.app, "tuneStation"), "two")
        }

        function test_at_random_a_town_and_not_this_one() {
            var made = globe()
            made.page.dice = function () { return 0 }
            made.page.forceActiveFocus()
            keyClick(Qt.Key_Z)
            compare(last(made.app, "place"), "n")
            bring(made)
            mouseClick(findChild(made.page, "randomButton"))
            compare(last(made.app, "place"), "w", "the other town, not the area")
            compare(made.stage.calls[made.stage.calls.length - 1], "fly w")
        }

        function typed(made, text) {
            made.page.find()
            var field = findChild(made.page, "words")
            tryVerify(function () { return field.activeFocus })
            field.text = text
            return field
        }
        function hits(made, text, places) {
            made.app.placeHits = JSON.stringify({ text: text, places: places, stations: [] })
            made.app.end("findPlaces", "ok")
        }

        function test_a_search_refused_is_asked_again_after_the_yes() {
            var made = globe({ settings: '{"radio-browser":true}' })
            typed(made, "haf")
            tryVerify(function () { return made.app.count("findPlaces") === 1 })
            made.app.settings = '{"radio-browser":false}'
            made.app.end("findPlaces", "failed", "no-consent")
            made.app.settings = '{"radio-browser":true}'
            tryVerify(function () { return made.app.count("findPlaces") === 2 })
        }

        function test_a_search_that_failed_says_so() {
            var made = globe()
            typed(made, "haf")
            tryVerify(function () { return made.app.count("findPlaces") === 1 })
            made.app.end("findPlaces", "failed", "the list is broken")
            var line = findChild(made.page, "nothing")
            verify(line.visible)
            verify(line.text.indexOf(made.page.t("fehlgeschlagen", "failed")) >= 0, line.text)
        }

        function test_enter_before_the_hits_takes_the_first_one() {
            var made = globe()
            typed(made, "nord")
            keyClick(Qt.Key_Return)
            compare(made.app.count("findPlaces"), 1, "asked at once")
            hits(made, "nord", ["n"])
            compare(last(made.app, "place"), "n")
        }

        function test_more_typed_after_enter_takes_nothing() {
            var made = globe()
            var field = typed(made, "nord")
            keyClick(Qt.Key_Return)
            field.text = "nordx"
            hits(made, "nord", ["n"])
            compare(made.app.count("place"), 0)
        }

        function test_another_choice_after_enter_goes_before_the_hits() {
            var made = globe()
            made.page.dice = function () { return 0 }
            typed(made, "west")
            keyClick(Qt.Key_Return)
            mouseClick(findChild(made.page, "randomButton"))
            compare(last(made.app, "place"), "n")
            hits(made, "west", ["w"])
            compare(made.app.count("place"), 1)

            typed(made, "wes")
            keyClick(Qt.Key_Return)
            made.page.showPlace()
            hits(made, "wes", ["w"])
            compare(made.app.count("place"), 1)
        }

        function test_escape_leaves_the_search_under_the_question() {
            var made = globe({ settings: '{"radio-browser":true}' })
            typed(made, "haf")
            tryVerify(function () { return made.app.count("findPlaces") === 1 })
            made.app.settings = '{"radio-browser":false}'
            made.app.end("findPlaces", "failed", "no-consent")
            made.page.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            compare(made.page.panel, "find")
        }

        function test_the_field_takes_only_so_much() {
            var made = globe()
            verify(typed(made, "a").maximumLength <= 200)
        }

        function test_narrow_the_sheet_leaves_after_a_station_is_taken() {
            var made = globe({}, { width: 500 })
            made.page.choose("n", "")
            bring(made)
            made.page.showPlace()
            panel(made).take(1)
            verify(!panel(made).visible)
        }

        function test_without_vulkan_a_line_says_how_the_station_is() {
            var made = globe({}, { vulkan: false })
            made.page.choose("n", "")
            bring(made)
            made.app.status = JSON.stringify({ onAir: { id: "live", name: "Hafenfunk", title: "",
                why: "the station answers HTTP 404", station: "one", placeId: "n", state: "failed" } })
            var line = findChild(made.page, "stationState")
            verify(line && line.visible)
            verify(line.text.indexOf("Hafenfunk") >= 0 && line.text.indexOf("404") >= 0, line.text)
            verify(line.text.indexOf("answers HTTP") < 0, "the reason in the person's words: " + line.text)
            compare(line.textFormat, Text.PlainText)
        }

        function test_without_vulkan_the_needs_name_it_for_the_globe_only() {
            var made = globe()
            verify(made.page.needs.indexOf(made.page.t("für die Erdkugel", "for the globe")) >= 0, made.page.needs)
        }

        function test_without_vulkan_the_list_is_the_way() {
            var made = globe({}, { vulkan: false })
            compare(made.app.count("places"), 1)
            verify(panel(made).visible)
            verify(findChild(made.page, "noVulkan").visible)
            made.page.choose("n", "")
            bring(made)
            compare(last(made.app, "tuneStation"), "one")
            compare(list(made).count, 2, "its stations")
        }
    }
}
