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

        readonly property var modes: [{ id: "wetter", de: "Wetter", en: "Weather" }]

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

        function popup(t) { return findChild(t.page, "palette") }
        // The palette's text field is the first thing in its content.
        function field(t) { return popup(t).contentItem.children[0] }

        function openPalette(t) {
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryVerify(function () { return field(t).activeFocus })
        }

        function test_each_language_shows_its_names_and_finds_the_other() {
            var de = Commands.commands({ modes: modes }, "de")
            var skip = de.filter(function (c) { return c.id === "skip" })[0]
            compare(skip.text, "Nächster Song")
            compare(skip.also, "Next song")
            compare(skip.keys, "Strg+Rechts")
            var en = Commands.commands({ modes: modes }, "en")
            var wetter = en.filter(function (c) { return c.id === "mode:wetter" })[0]
            compare(wetter.text, "Mode: Weather")
            compare(wetter.also, "Modus: Wetter")
            compare(en.filter(function (c) { return c.id === "toggle" })[0].keys, "Space")
            compare(de.filter(function (c) { return c.id === "toggle" })[0].keys, "Leertaste")
        }

        function test_fallback_names_the_text() {
            compare(Commands.fallback(" qq ", "de").text, "Suchen nach „qq“")
            compare(Commands.fallback("qq", "en").text, "Search for “qq”")
        }

        function test_ctrl_k_opens_and_escape_closes() {
            var t = open()
            openPalette(t)
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return !popup(t).visible })
        }

        function test_ctrl_shift_p_opens() {
            var t = open()
            keyClick(Qt.Key_P, Qt.ControlModifier | Qt.ShiftModifier)
            tryVerify(function () { return field(t).activeFocus })
            keyClick(Qt.Key_Escape)
        }

        function test_typing_filters_in_both_languages_and_enter_runs() {
            var t = open()
            openPalette(t)
            field(t).text = "next"
            compare(ids(popup(t).entries), ["skip"])
            field(t).text = "nächster"
            compare(ids(popup(t).entries), ["skip"])
            keyClick(Qt.Key_Return)
            compare(t.app.count("skip"), 1)
            tryVerify(function () { return !popup(t).visible })
        }

        function test_arrows_move() {
            var t = open()
            openPalette(t)
            field(t).text = "sleep"
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(t.app.calls[t.app.calls.length - 1].kind, "sleep")
            compare(t.app.calls[t.app.calls.length - 1].args, ["after", 15])
        }

        function test_settings_and_modes() {
            var t = open()
            openPalette(t)
            field(t).text = "settings"
            keyClick(Qt.Key_Return)
            tryCompare(fakeWindow, "settingsOpened", 1)

            openPalette(t)
            field(t).text = "weather"
            keyClick(Qt.Key_Return)
            tryCompare(fakeWindow, "opened", "wetter")
        }

        function test_no_hit_offers_the_search() {
            var t = open()
            openPalette(t)
            field(t).text = "qqqzzz"
            compare(ids(popup(t).entries), ["search"])
            keyClick(Qt.Key_Return)
            tryCompare(t.page, "tab", 1)
            compare(findChild(t.page, "words").text, "qqqzzz")
        }
    }
}
