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
            space: function (made) {
                made.page.forceActiveFocus()
                keyClick(Qt.Key_Space)
            },
            wait: function (made, ms) { wait(ms) }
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
            return [["enter", "l"], ["brought", "l"], ["status", "l1", "l", state], ["wait", 500]]
        }

        function test_flows_data() {
            var again = [["enter", "l"], ["brought", "l"]]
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
                  tuned: [] }
            ]
        }

        function test_flows(row) {
            var made = globe()
            row.steps.forEach(function (step) { run(made, step) })
            compare(tuned(made.app), row.tuned)
            compare(made.page.held.id, row.held)
            compare(made.app.count("pause"), row.pauses)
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
