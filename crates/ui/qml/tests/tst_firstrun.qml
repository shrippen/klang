import QtQuick
import QtTest
import Kante

// A klang without a server greets instead of failing: address, user and password, "Connect",
// and the start page once Navidrome answers.
Item {
    id: host
    width: 1100
    height: 760

    ShellCase {
        id: shell
        name: "FirstRun"
        host: host

        function said(state, problem) {
            return JSON.stringify({ navidrome: { state: state, problem: problem }, audiomuse: { state: "off" },
                                    player: { state: "ok" } })
        }
        function fresh(width) {
            var t = start("jetzt", width ? { width: width } : {},
                          { ready: false, muse: false, connection: said("failed", "missing") })
            tryVerify(function () { return page(t) !== null })
            return t
        }
        function typed(t, name, text) {
            var field = findChild(page(t), name)
            verify(field, name)
            field.forceActiveFocus()
            keyClick(Qt.Key_A, Qt.ControlModifier)
            for (var i = 0; i < text.length; i++) {
                keyClick(text[i])
            }
        }

        function test_greets_without_a_server_data() {
            return [{ tag: "broad", width: 1100 }, { tag: "narrow", width: 460 }]
        }
        function test_greets_without_a_server(data) {
            var t = fresh(data.width)
            var welcome = findChild(page(t), "welcome")
            verify(welcome, "no welcome")
            tryCompare(welcome, "visible", true)
            compare(findChild(page(t), "now").visible, false)
            compare(findChild(page(t), "rest").visible, false)
            // Nothing is asked of a server there is none.
            compare(t.app.count("picks"), 0)
            compare(t.app.count("shelf"), 0)
        }

        function test_keys_connect_and_the_start_page_follows() {
            var t = fresh(0)
            typed(t, "address", "http://a")
            keyClick(Qt.Key_Tab)
            typed(t, "user", "me")
            keyClick(Qt.Key_Tab)
            typed(t, "password", "pw")
            keyClick(Qt.Key_Return)
            compare(t.app.count("reconnect"), 1)
            var sets = t.app.calls.filter(function (c) { return c.kind === "setSetting" })
                .map(function (c) { return c.args[0] })
            verify(sets.indexOf("navidrome.url") >= 0, sets)
            verify(sets.indexOf("navidrome.password") >= 0, sets)

            // Checking and refused: still the greeting, with the settings' words.
            t.app.connection = said("checking")
            compare(findChild(page(t), "welcome").visible, true)
            t.app.connection = said("failed", "rejected")
            compare(findChild(page(t), "welcome").visible, true)
            t.app.connection = said("ok")
            t.app.ready = true
            tryCompare(findChild(page(t), "welcome"), "visible", false)
            tryVerify(function () { return t.app.count("picks") > 0 }, 5000)
        }

        // What the service says of a missing address is the greeting's to say.
        function test_no_banner_for_a_server_not_set_up() {
            var t = fresh(0)
            t.app.trouble = "Navidrome is not set up; see the settings"
            compare(findChild(page(t), "trouble").visible, false)
            t.app.trouble = "The player did not open: no"
            compare(findChild(page(t), "trouble").visible, true)
        }

        function test_a_server_that_is_only_away_is_not_greeted() {
            var t = start("jetzt", {}, { ready: false, connection: said("failed", "unreachable") })
            tryVerify(function () { return page(t) !== null })
            compare(findChild(page(t), "welcome").visible, false)
        }
    }

    Component {
        id: loadMaker
        Loader {
            source: "../LoadState.qml"
        }
    }

    TestCase {
        name: "FirstRunLoads"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))

        property Component welcomeMaker: Qt.createComponent(Qt.resolvedUrl("../Welcome.qml"))

        // Kante's text on Kante's card, whatever colour the desktop or the page hands down:
        // it read black on the dark card.
        function test_the_greeting_wears_the_looks_colour() {
            var kind = KanteStyle.kind
            KanteStyle.kind = KanteStyle.Kind.Kante
            KanteStyle.ownPalette = KanteStyle.makePalette(KanteStyle.Brightness.Dark, "yellow", "warm")
            var app = createTemporaryObject(fakeMaker, host)
            var welcome = createTemporaryObject(welcomeMaker, host, { app: app, width: 600, height: 600 })
            verify(welcome, welcomeMaker.errorString())
            var lead = findChild(welcome, "welcomeLead")
            verify(lead, "no first sentence")
            compare(String(lead.color), String(KanteStyle.textColor))
            KanteStyle.ownPalette = null
            KanteStyle.kind = kind
        }

        // A mode or a tab without a server: no "Loading failed".
        function test_a_load_without_a_server_is_no_failure() {
            var app = createTemporaryObject(fakeMaker, host, {
                connection: JSON.stringify({ navidrome: { state: "failed", problem: "missing" } }) })
            var loader = createTemporaryObject(loadMaker, host)
            var load = loader.item
            load.app = app
            load.request = app.loadShelf("newest", 1)
            app.end("shelf", "failed", "Navidrome is not set up; see the settings")
            var words = []
            function collect(item) {
                if (item.title !== undefined && item.visible) {
                    words.push(item.title)
                }
                for (var i = 0; i < item.children.length; i++) {
                    collect(item.children[i])
                }
            }
            collect(load)
            verify(words.length === 1 && (words[0] === "No server yet" || words[0] === "Noch kein Server"), words)
        }
    }
}
