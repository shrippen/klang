import QtQuick
import QtTest
import "../commands.js" as Commands

// The command palette: its filter (pure), and Ctrl+K over the player with FakeApp.
Item {
    id: root
    width: 460
    height: 800

    QtObject {
        id: fakeWindow
        property string opened
        property int settingsOpened: 0
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }, { id: "wetter", de: "Wetter", en: "Weather" }]
        function openMode(id) { opened = id }
        function openSettings() { settingsOpened++ }
    }

    TestCase {
        name: "Palette"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        readonly property var sample: Commands.commands({ modes: [{ id: "wetter", de: "Wetter", en: "Weather" }] })

        function ids(list) { return list.map(function (e) { return e.id }) }

        function open() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, maker.errorString())
            page.forceActiveFocus()
            wait(50)
            return { app: app, page: page }
        }

        function palette(t) {
            return findChild(findChild(t.page, "palette").contentItem, "paletteField")
        }

        function test_filter_needs_every_word_in_any_case() {
            compare(ids(Commands.matches(sample, "SCHLAF 15", "de")), ["sleep:after:15"])
            compare(ids(Commands.matches(sample, "next", "de")), ["skip"])
            compare(ids(Commands.matches(sample, "nächster", "en")), ["skip"])
        }

        function test_empty_text_lists_all() {
            compare(Commands.matches(sample, "", "de").length, sample.length)
        }

        function test_names_in_both_languages_match() {
            verify(ids(Commands.matches(sample, "weather", "de")).indexOf("mode:wetter") >= 0)
            verify(ids(Commands.matches(sample, "wetter", "en")).indexOf("mode:wetter") >= 0)
        }

        function test_unknown_text_offers_a_search() {
            var hits = Commands.matches(sample, "  qqq xyz ", "en")
            compare(hits.length, 1)
            compare(Commands.searchText(hits[0].id), "qqq xyz")
        }

        function test_ctrl_k_opens_and_escape_closes() {
            var t = open()
            keyClick(Qt.Key_K, Qt.ControlModifier)
            var field = palette(t)
            verify(field)
            tryVerify(function () { return field.activeFocus })
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return !findChild(t.page, "palette").visible })
        }

        function test_ctrl_shift_p_opens() {
            var t = open()
            keyClick(Qt.Key_P, Qt.ControlModifier | Qt.ShiftModifier)
            var field = palette(t)
            tryVerify(function () { return palette(t).activeFocus })
            keyClick(Qt.Key_Escape)
        }

        function test_typing_filters_and_enter_runs() {
            var t = open()
            keyClick(Qt.Key_K, Qt.ControlModifier)
            var field = palette(t)
            tryVerify(function () { return field.activeFocus })
            palette(t).text = "next"
            var list = findChild(findChild(t.page, "palette").contentItem, "paletteList")
            compare(list.count, 1)
            keyClick(Qt.Key_Return)
            compare(t.app.count("skip"), 1)
            tryVerify(function () { return !findChild(t.page, "palette").visible })
        }

        function test_arrows_move() {
            var t = open()
            keyClick(Qt.Key_K, Qt.ControlModifier)
            var field = palette(t)
            tryVerify(function () { return field.activeFocus })
            palette(t).text = "sleep"
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(t.app.calls[t.app.calls.length - 1].kind, "sleep")
            compare(t.app.calls[t.app.calls.length - 1].args, ["after", 15])
        }

        function test_settings_and_modes() {
            var t = open()
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryVerify(function () { return palette(t).activeFocus })
            palette(t).text = "einstellungen"
            keyClick(Qt.Key_Return)
            tryCompare(fakeWindow, "settingsOpened", 1)

            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryVerify(function () { return palette(t).activeFocus })
            palette(t).text = "weather"
            keyClick(Qt.Key_Return)
            tryCompare(fakeWindow, "opened", "wetter")
        }

        function test_unknown_text_searches() {
            var t = open()
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryVerify(function () { return palette(t).activeFocus })
            palette(t).text = "qqqzzz"
            keyClick(Qt.Key_Return)
            tryCompare(t.page, "tab", 1)
            compare(findChild(t.page, "words").text, "qqqzzz")
        }
    }
}
