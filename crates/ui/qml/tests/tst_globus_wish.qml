import QtQuick
import QtCore
import QtTest

// What the person wished for on the globe against what the player says, as tables of flows:
// wished, tried, playing, given up.
Item {
    id: root
    width: 800; height: 600

    ModeCase {
        name: "GlobusWish"
        host: root

        readonly property var lists: ({
            n: ["one", "two"], s: ["solo"], t: ["t1", "t2"], l: ["l1"]
        })
        readonly property var places: Object.keys(lists).map(function (id, i) {
            return { id: id, name: "Ort " + id, country: "DE", kind: "town", lat: 40 + i, lon: 10, stations: lists[id].length }
        })
        property int files: 0
        property int says: 0

        function globe() {
            files++
            var made = open("Globus", { places: JSON.stringify(places), settings: '{"radio-browser":true}' }, {
                vulkan: true,
                stageFile: Qt.resolvedUrl("FakeGlobe.qml"),
                memoryFile: StandardPaths.writableLocation(StandardPaths.CacheLocation) + "/globus-wish-" + Date.now() + "-" + files + ".conf",
                stationWaitMs: 300,
                failedWaitMs: 50
            })
            made.stage = findChild(made.page, "stage").item
            made.app.end("places", "ok")
            return made
        }

        function list(place) {
            return { id: place, stations: lists[place].map(function (id) {
                return { id: id, name: id, tags: [], codec: "MP3", bitrate: 128, secure: true }
            }) }
        }

        // Each a new string, as the service's by its position.
        function say(made, status) {
            says++
            made.app.status = JSON.stringify(Object.assign({ position: says }, status))
        }

        readonly property var doing: ({
            status: function (made, name, place, state) {
                say(made, { onAir: { id: "live", name: name, title: "", why: "", station: name, placeId: place, state: state } })
            },
            song: function (made, id) { say(made, { song: { id: id, title: id } }) },
            enter: function (made, place) {
                made.stage.cross = place
                made.page.playHere()
            },
            brought: function (made, place) {
                made.app.place = JSON.stringify(list(place))
                made.app.end("place", "ok")
            },
            paused: function (made, name, place) {
                say(made, { paused: true, onAir: { id: "live", name: name, title: "", why: "", station: name,
                    placeId: place, state: "paused" } })
            },
            pick: function (made, i) { made.page.pick(i) },
            step: function (made, by) { made.page.step(by) },
            choose: function (made, place) { made.page.choose(place, "") },
            space: function (made) {
                made.page.forceActiveFocus()
                keyClick(Qt.Key_Space)
            },
            wait: function (made, ms) { wait(ms) },
            // The page gives up on a timer of its own, late under load.
            gaveUp: function (made) { tryVerify(function () { return none(made) }, 5000, "\"no station plays\"") }
        })

        // One step of a flow.
        function run(made, step) {
            doing[step[0]].apply(null, [made].concat(step.slice(1)))
        }

        function tuned(app) {
            return app.calls.filter(function (c) { return c.kind === "tuneStation" }).map(function (c) { return c.args[0] })
        }

        function none(made) {
            var about = findChild(made.page, "aboutStation").text
            return about.indexOf(made.page.t("Kein Sender", "No station")) >= 0
        }

        // The only station of "l" tried and given up, `state` as the player leaves it.
        function givenUp(state) {
            return [["enter", "l"], ["brought", "l"], ["status", "l1", "l", state],
                    state === "retrying" ? ["gaveUp"] : ["wait", 500]]
        }

        function test_flows_data() {
            var again = [["enter", "l"], ["brought", "l"]]
            var on = [["enter", "n"], ["brought", "n"], ["status", "one", "n", "playing"]]
            return [
                { tag: "given up, then it plays", steps: givenUp("failed").concat([["status", "l1", "l", "playing"]]),
                  tuned: ["l1"], none: false, held: "l", pauses: 0 },
                { tag: "retrying, given up", steps: givenUp("retrying"),
                  tuned: ["l1"], none: true, held: "l", pauses: 0 },
                { tag: "retrying, given up, then it plays", steps: givenUp("retrying").concat([["status", "l1", "l", "playing"]]),
                  tuned: ["l1"], none: false, held: "l", pauses: 0 },
                { tag: "retrying, given up, Enter", steps: givenUp("retrying").concat(again),
                  tuned: ["l1", "l1"], none: false, held: "l", pauses: 1 },
                { tag: "retrying, given up, Space", steps: givenUp("retrying").concat([["space"]]),
                  tuned: ["l1", "l1"], none: false, held: "l", pauses: 1 },
                { tag: "given up, paused, Enter", steps: givenUp("retrying").concat([["paused", "l1", "l"]], again),
                  tuned: ["l1", "l1"], none: false, held: "l", pauses: 0 },
                { tag: "paused while another place loads", held: "n", none: false, pauses: 0,
                  steps: on.concat([["enter", "t"], ["paused", "one", "n"], ["brought", "t"]]), tuned: ["one"] },
                { tag: "paused before, another place", held: "t", none: false, pauses: 0,
                  steps: on.concat([["paused", "one", "n"], ["enter", "t"], ["paused", "one", "n"], ["brought", "t"]]),
                  tuned: ["one", "t1"] },
                { tag: "three places before the first says anything", held: "t", none: false, pauses: 0,
                  steps: [["status", "solo", "s", "playing"], ["enter", "n"], ["brought", "n"], ["enter", "t"],
                          ["brought", "t"], ["status", "one", "n", "connecting"], ["status", "one", "n", "playing"],
                          ["status", "t1", "t", "failed"], ["wait", 150]],
                  tuned: ["one", "t1", "t2"] },
                { tag: "back to the first before the second says anything", held: "s", none: false, pauses: 0,
                  steps: [["status", "solo", "s", "playing"], ["brought", "s"], ["enter", "n"], ["brought", "n"],
                          ["enter", "s"], ["brought", "s"]],
                  tuned: ["one", "solo"] },
                { tag: "own music while a station is tried", held: "n", none: false, pauses: 0,
                  steps: [["enter", "n"], ["brought", "n"], ["song", "mine"], ["wait", 500]],
                  tuned: ["one"] },
                { tag: "own music while the place loads", held: "", none: false, pauses: 0,
                  steps: [["enter", "n"], ["song", "mine"], ["brought", "n"]],
                  tuned: [] },
                { tag: "back to the station on before the other says anything", held: "n", none: false, pauses: 0,
                  steps: on.concat([["pick", 1], ["pick", 0]]), tuned: ["one", "two", "one"] },
                { tag: "next station while another place loads", held: "n", none: false, pauses: 0,
                  steps: on.concat([["enter", "t"], ["step", 1], ["status", "two", "n", "playing"], ["brought", "t"],
                                    ["wait", 500]]),
                  tuned: ["one", "two"] },
                { tag: "paused, the place chosen again", held: "n", none: false, pauses: 0, resumes: 1,
                  steps: on.concat([["paused", "one", "n"], ["choose", "n"]]), tuned: ["one"] },
                { tag: "paused, Enter on the place", held: "n", none: false, pauses: 0, resumes: 1,
                  steps: on.concat([["paused", "one", "n"], ["enter", "n"]]), tuned: ["one"] }
            ]
        }

        function test_flows(row) {
            var made = globe()
            row.steps.forEach(function (step) { run(made, step) })
            compare(tuned(made.app), row.tuned)
            compare(made.page.held.id, row.held)
            compare(made.app.count("pause"), row.pauses)
            compare(made.app.count("resume"), row.resumes || 0)
            if (row.held !== "") {
                compare(none(made), row.none, "\"no station plays\"")
            }
        }

        function test_a_drag_on_the_card_leaves_the_globe() {
            var made = globe()
            run(made, ["enter", "n"])
            run(made, ["brought", "n"])
            var card = findChild(made.page, "card")
            var before = made.stage.calls.length
            mouseDrag(card, 10, 10, 100, 40)
            mouseDrag(findChild(card, "nextStation"), 5, 5, 30, 0)
            compare(made.stage.calls.slice(before), [])
        }

        function test_a_drag_on_the_card_keeps_the_rest() {
            var made = globe()
            run(made, ["enter", "n"])
            run(made, ["brought", "n"])
            made.page.forceActiveFocus()
            made.stage.cross = "t"
            keyClick(Qt.Key_Left)
            var card = findChild(made.page, "card")
            mousePress(card, 10, 10)
            mouseMove(card, 60, 30)
            mouseMove(card, 110, 50)
            wait(made.page.restMs + 200)
            mouseRelease(card, 110, 50)
            tryVerify(function () { return made.app.calls.some(function (c) { return c.kind === "place" && c.args[0] === "t" }) })
        }

        Item { id: elsewhere; focus: true }

        function test_a_yes_given_elsewhere_leaves_the_keys_there() {
            var made = globe()
            run(made, ["enter", "n"])
            made.app.settings = '{"radio-browser":false}'
            made.app.end("place", "failed", "no-consent")
            elsewhere.forceActiveFocus()
            made.app.settings = '{"radio-browser":true}'
            verify(elsewhere.activeFocus)
        }

        function test_keys_work_after_the_yes() {
            var made = globe()
            run(made, ["enter", "n"])
            made.app.end("place", "failed", "no-consent")
            mouseClick(findChild(made.page, "radioConsentAgree"))
            made.stage.cross = "t"
            keyClick(Qt.Key_Return)
            compare(made.app.calls[made.app.calls.length - 1].args[0], "t")
        }

        function test_a_yes_given_in_the_settings_takes_the_question_away() {
            var made = globe()
            run(made, ["enter", "n"])
            made.app.settings = '{"radio-browser":false}'
            made.app.end("place", "failed", "no-consent")
            var consent = findChild(made.page, "consent")
            verify(consent.visible)
            made.app.settings = '{"radio-browser":true}'
            tryVerify(function () { return !consent.visible })
        }
    }
}
