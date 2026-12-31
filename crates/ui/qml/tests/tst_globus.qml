import QtQuick
import QtCore
import QtTest
import "../modes/globus.js" as Globe

Item {
    id: root
    width: 800; height: 600

    ModeCase {
        name: "Globus"
        host: root

        readonly property var places: [
            { id: "n", name: "Nordhafen", country: "DE", kind: "town", lat: 54, lon: 10, stations: 2 },
            { id: "s", name: "Südland", country: "FR", kind: "area", lat: 44, lon: 3, stations: 1 }
        ]
        readonly property var harbour: ({ id: "n", stations: [
            { id: "one", name: "Hafenfunk", tags: ["news"], codec: "MP3", bitrate: 128, secure: true },
            { id: "two", name: "<b>Deichwelle</b>", tags: [], codec: "MP3", bitrate: 96, secure: false }
        ] })

        property int files: 0

        // A memory of its own, so that no test finds another's last view.
        function memory() {
            files++
            return StandardPaths.writableLocation(StandardPaths.CacheLocation) + "/globus-test-" + Date.now() + "-" + files + ".conf"
        }

        // The page with its places asked for, and the stand-in stage.
        function globe(props, given) {
            var made = open("Globus", Object.assign({ places: JSON.stringify(places) }, props || {}), Object.assign({
                vulkan: true,
                stageFile: Qt.resolvedUrl("FakeGlobe.qml"),
                memoryFile: memory(),
                stationWaitMs: 300,
                failedWaitMs: 50
            }, given || {}))
            made.stage = findChild(made.page, "stage").item
            verify(made.stage)
            return made
        }

        function on(app, station, place, state) {
            app.status = JSON.stringify({ onAir: {
                id: "live", name: station === "one" ? "Hafenfunk" : "Deichwelle", state: state || "playing",
                why: "", title: "", station: station, placeId: place } })
        }

        // Rest over `place`, and its stations arrive.
        function arrive(made, place) {
            made.stage.cross = place
            made.page.steer()
            tryVerify(function () { return made.app.count("place") > 0 })
            made.app.place = JSON.stringify(harbour)
            made.app.end("place", "ok")
        }

        function test_the_globe_is_told_the_frame_rate() {
            var made = globe()
            compare(made.page.rate, 60)
            made.app.settings = JSON.stringify({ "frame-rate": "30" })
            compare(made.page.rate, 30)
        }

        function test_a_rest_plays_the_place_under_the_cross() {
            var made = globe()
            made.app.end("places", "ok")
            made.stage.cross = "n"
            made.page.steer()
            compare(made.app.count("place"), 0, "not before it has rested")
            arrive(made, "n")
            compare(made.app.count("tuneStation"), 1)
            compare(made.app.calls.filter(function (c) { return c.kind === "tuneStation" })[0].args[0], "one")
        }

        function test_nothing_plays_before_the_person_moves() {
            var made = globe()
            made.app.end("places", "ok")
            made.stage.cross = "n"
            wait(1000)
            compare(made.app.count("place"), 0)
        }

        function test_next_and_previous_go_round_the_place() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            on(made.app, "one", "n")
            made.page.forceActiveFocus()
            keyClick(Qt.Key_PageDown)
            compare(made.app.calls[made.app.calls.length - 1].args[0], "two")
            keyClick(Qt.Key_PageDown)
            compare(made.app.calls[made.app.calls.length - 1].args[0], "one")
            keyClick(Qt.Key_PageUp)
            compare(made.app.calls[made.app.calls.length - 1].args[0], "two")
        }

        function test_place_and_station_are_named_as_plain_text() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            var card = findChild(made.page, "card")
            verify(card.visible)
            compare(findChild(card, "placeName").text, "Nordhafen")
            compare(findChild(card, "stationName").text, "Hafenfunk")
            made.page.step(1)
            compare(findChild(card, "stationName").text, "<b>Deichwelle</b>")
            compare(findChild(card, "stationName").textFormat, Text.PlainText)
            compare(findChild(card, "placeName").textFormat, Text.PlainText)
        }

        function test_an_area_says_that_the_place_is_unknown() {
            var made = globe()
            made.app.end("places", "ok")
            verify(made.page.stagePlaces.indexOf("Südland") > 0)
            compare(JSON.parse(made.page.stagePlaces)[1].name, made.page.t("Südland, ohne genauen Ort", "Südland, exact place unknown"))
            compare(JSON.parse(made.page.stagePlaces)[0].name, "Nordhafen")
        }

        function test_a_station_heard_already_is_shown_and_not_tuned_again() {
            var made = globe()
            on(made.app, "two", "n")
            made.app.end("places", "ok")
            tryVerify(function () { return made.app.count("place") > 0 })
            made.app.place = JSON.stringify(harbour)
            made.app.end("place", "ok")
            compare(made.app.count("tuneStation"), 0)
            compare(made.page.index, 1)
        }

        function test_a_click_flies_there_and_plays_that_place_on_arrival() {
            var made = globe()
            made.app.end("places", "ok")
            made.stage.pointed = "s"
            made.stage.cross = "n"
            mouseClick(made.page, 200, 200)
            compare(made.stage.calls[made.stage.calls.length - 1], "fly s")
            wait(1000)
            compare(made.app.count("place"), 0, "still flying")
            made.stage.moving = false
            tryVerify(function () { return made.app.count("place") > 0 })
            compare(made.app.calls[made.app.calls.length - 1].args[0], "s")
        }

        function test_the_keys_move_and_zoom_and_enter_plays_at_once() {
            var made = globe()
            made.app.end("places", "ok")
            made.page.forceActiveFocus()
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Plus)
            keyClick(Qt.Key_Minus)
            compare(made.stage.calls.slice(-3), ["drag", "nearer", "farther"])
            made.stage.cross = "n"
            keyClick(Qt.Key_Return)
            compare(made.app.count("place"), 1)
        }

        function test_without_the_yes_it_asks_and_loads_after_it() {
            var made = globe()
            made.app.end("places", "failed", "no-consent")
            var consent = findChild(made.page, "consent")
            verify(consent.visible)
            var button = findChild(consent, "radioConsentAgree")
            mouseClick(button)
            compare(made.app.count("places"), 2)
            made.app.end("places", "ok")
            tryVerify(function () { return !consent.visible })
        }

        function tuned(app) {
            return app.calls.filter(function (c) { return c.kind === "tuneStation" }).map(function (c) { return c.args[0] })
        }

        function test_a_station_that_does_not_play_gives_way_once_round() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            on(made.app, "one", "n", "failed")
            tryVerify(function () { return tuned(made.app).length === 2 })
            on(made.app, "two", "n", "failed")
            wait(500)
            compare(tuned(made.app), ["one", "two"])
            verify(findChild(made.page, "aboutStation").text.indexOf(made.page.t("Kein Sender", "No station")) >= 0)
        }

        function test_a_station_that_never_answers_gives_way() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            tryVerify(function () { return tuned(made.app).length === 2 })
        }

        function test_a_station_that_plays_stays() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            on(made.app, "one", "n", "connecting")
            on(made.app, "one", "n", "playing")
            wait(500)
            compare(tuned(made.app), ["one"])
        }

        function test_another_place_ends_the_search() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            on(made.app, "one", "n", "failed")
            made.stage.cross = "s"
            made.page.playHere()
            wait(500)
            compare(tuned(made.app), ["one"])
        }

        function test_an_area_on_a_town_is_reached_by_asking_again() {
            var made = globe()
            made.app.end("places", "ok")
            made.stage.twins = { n: "s", s: "n" }
            made.stage.cross = "n"
            made.page.playHere()
            compare(made.app.calls[made.app.calls.length - 1].args[0], "n", "the town first")
            made.page.playHere()
            compare(made.app.calls[made.app.calls.length - 1].args[0], "s")
            made.page.playHere()
            compare(made.app.calls[made.app.calls.length - 1].args[0], "n")

            made.stage.pointed = "n"
            mouseClick(made.page, 200, 200)
            compare(made.page.aimed, "s")
        }

        function test_no_notice_about_a_missing_song() {
            var made = globe()
            on(made.app, "one", "n")
            var notice = findChild(made.page, "radioNotice")
            verify(!notice || !notice.visible)
        }

        function test_drag_and_wheel_move_the_globe() {
            var made = globe()
            made.app.end("places", "ok")
            mouseDrag(made.page, 300, 200, 120, 60)
            verify(made.stage.calls.indexOf("drag") >= 0)
            verify(made.stage.calls.indexOf("glide") >= 0)
            mouseWheel(made.page, 300, 200, 0, 120)
            compare(made.stage.calls[made.stage.calls.length - 1], "nearer")
            mouseWheel(made.page, 300, 200, 0, -120)
            compare(made.stage.calls[made.stage.calls.length - 1], "farther")
        }

        function test_the_last_view_is_kept() {
            var file = memory()
            var made = globe({}, { memoryFile: file })
            made.app.end("places", "ok")
            made.page.steer()
            tryVerify(function () { return made.page.memory.height === 0.5 })
            wait(700) // Settings writes a moment later
            var again = globe({}, { memoryFile: file })
            compare(again.stage.calls[0], "look 12 34 0.5")
        }

        function test_a_southern_time_zone_starts_over_its_city() {
            var south = places.concat([{ id: "b", name: "São Paulo", country: "BR", kind: "town", lat: -23.5, lon: -46.6, stations: 9 }])
            var made = globe({ places: JSON.stringify(south) })
            made.stage.zone = "Sao_Paulo"
            made.app.end("places", "ok")
            compare(made.stage.calls[made.stage.calls.length - 1], "look -23.5 -46.6 1.2")
        }

        function other(app, fields) {
            app.status = JSON.stringify(fields)
        }

        function card(made) {
            return findChild(made.page, "card")
        }

        // The place "n" with its first station alone.
        function lone(made) {
            made.stage.cross = "n"
            made.page.playHere()
            made.app.place = JSON.stringify({ id: "n", stations: [harbour.stations[0]] })
            made.app.end("place", "ok")
        }

        function test_a_status_of_the_place_before_does_not_end_the_search() {
            var made = globe()
            on(made.app, "solo", "s")
            made.app.end("places", "ok")
            made.stage.cross = "n"
            made.page.playHere()
            made.app.place = JSON.stringify(harbour)
            made.app.end("place", "ok")
            compare(tuned(made.app), ["one"])
            other(made.app, { onAir: { id: "live", name: "Solo", state: "playing", title: "late", station: "solo", placeId: "s" } })
            on(made.app, "one", "n", "connecting")
            on(made.app, "one", "n", "failed")
            tryVerify(function () { return tuned(made.app).length === 2 })
            compare(tuned(made.app), ["one", "two"])
        }

        function test_other_music_ends_the_search() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            other(made.app, { song: { id: "mine", title: "Mine" } })
            wait(500)
            compare(tuned(made.app), ["one"])
        }

        function test_a_yes_taken_back_is_asked_for_again_at_a_place() {
            var made = globe()
            made.app.end("places", "ok")
            made.stage.cross = "n"
            made.page.playHere()
            made.app.end("place", "failed", "no-consent")
            var consent = findChild(made.page, "consent")
            verify(consent.visible)
            mouseClick(findChild(consent, "radioConsentAgree"))
            tryVerify(function () { return !consent.visible })
        }

        function test_a_yes_taken_back_is_asked_for_again_at_a_station() {
            var made = globe()
            made.app.end("places", "ok")
            arrive(made, "n")
            made.page.step(1)
            made.app.end("tuneStation", "failed", "no-consent")
            verify(findChild(made.page, "consent").visible)
            verify(!card(made).visible)
            wait(500)
            compare(tuned(made.app), ["one", "two"])
            compare(findChild(made.page, "aboutStation").text.indexOf(made.page.t("Kein Sender", "No station")), -1)
        }

        function test_the_card_lets_nothing_through() {
            var made = globe()
            made.app.end("places", "ok")
            lone(made)
            verify(card(made).visible)
            made.stage.pointed = "s"
            var before = made.stage.calls.length
            mouseClick(card(made), 10, 10)
            mouseClick(findChild(made.page, "nextStation"))
            mouseWheel(card(made), 10, 10, 0, 120)
            compare(made.stage.calls.slice(before), [])
        }

        function test_a_wheel_in_flight_drops_the_light_aimed_at() {
            var made = globe()
            made.app.end("places", "ok")
            made.stage.pointed = "s"
            made.stage.cross = "n"
            mouseClick(made.page, 200, 200)
            mouseWheel(made.page, 300, 200, 0, 120)
            made.stage.moving = false
            tryVerify(function () { return made.app.count("place") > 0 })
            compare(made.app.calls[made.app.calls.length - 1].args[0], "n")
        }

        function test_a_failed_station_alone_is_tried_again() {
            var made = globe()
            made.app.end("places", "ok")
            lone(made)
            on(made.app, "one", "n", "failed")
            made.page.playHere()
            compare(made.app.count("place"), 2)

            made.page.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(made.app.count("resume"), 1)
            compare(made.app.count("pause"), 0)

            made.stage.pointed = "n"
            made.app.place = JSON.stringify({ id: "n", stations: [harbour.stations[0]] })
            made.app.end("place", "ok")
            mouseClick(made.page, 200, 200)
            made.stage.moving = false
            tryVerify(function () { return made.app.count("place") === 3 })
        }

        function test_a_touchpad_zooms_too() {
            var made = globe()
            var wheel = findChild(made.page, "wheel")
            compare(wheel.acceptedDevices, PointerDevice.Mouse | PointerDevice.TouchPad)
        }

        function test_loading_and_failure_are_said() {
            var made = globe()
            compare(findChild(made.page, "load").phase, "loading")
            made.app.trouble = "kaputt"
            made.app.end("places", "failed", "kaputt")
            verify(says(made.page, "kaputt"))
        }

        function test_without_vulkan_a_notice_and_no_stage() {
            var app = createTemporaryObject(fakeMaker, root, {})
            var maker = Qt.createComponent(Qt.resolvedUrl("../modes/Globus.qml"))
            var page = createTemporaryObject(maker, root, { app: app, window: null, width: 800, height: 600, vulkan: false })
            verify(page, maker.errorString())
            wait(100)
            compare(app.count("places"), 1)
            app.end("places", "ok")
            verify(findChild(page, "noVulkan").visible)
            compare(findChild(page, "stage").item, null)
        }

        function test_the_first_view_is_the_time_zones_then_the_last_one() {
            var none = { height: -1 }
            // Berlin: standard time an hour ahead of UTC, summer time two.
            compare(Globe.start(none, -60, -120).lon, 15)
            compare(Globe.start(none, 300, 240).lon, -75)
            var last = { lat: 1, lon: 2, height: 0.5 }
            compare(Globe.start(last, -60, -60), last)
        }
    }
}
