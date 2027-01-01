import QtQuick
import QtTest
import QtQuick.Controls as QQC2
import "../commands.js" as Commands
import "../headtracking.js" as Tracking

// The command palette: its filter (pure), and Ctrl+K over the player with FakeApp.
Item {
    id: root
    width: 460
    height: 800

    QtObject {
        id: fakeWindow
        property string opened
        property int settingsOpened: 0
        property int quits: 0
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }, { id: "wetter", de: "Wetter", en: "Weather" }]
        function openMode(id) { opened = id }
        function openSettings() { settingsOpened++ }
        function quit() { quits++ }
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

        readonly property bool german: Qt.locale().name.substring(0, 2) === "de"
        function t2(de, en) { return german ? de : en }

        // Clicks the shortcut as the English palette shows it, e.g. "Ctrl+Right".
        function press(shown) {
            var parts = shown.split("+")
            var name = parts.pop()
            var modifiers = parts.indexOf("Ctrl") >= 0 ? Qt.ControlModifier : Qt.NoModifier
            keyClick(name === "," ? Qt.Key_Comma : Qt["Key_" + name], modifiers)
        }

        function playing() {
            var t = open()
            t.app.status = JSON.stringify({ song: { id: "a", title: "A", artist: "B", duration: 100 }, position: 1, length: 100 })
            return t
        }

        // What the palette shows, in order: text and keys, German and English.
        function test_the_list_as_shown() {
            var shown = function (lang) {
                return Commands.commands({}, lang).map(function (c) { return c.text + (c.keys ? " [" + c.keys + "]" : "") })
            }
            compare(shown("de"), [
                "Abspielen / Pause [Leertaste]", "Nächster Song [Strg+Rechts]", "Vorheriger Song [Strg+Links]",
                "Lauter [Strg+Hoch]", "Leiser [Strg+Runter]", "Warteschlange mischen",
                "Nicht wiederholen", "Alles wiederholen", "Song wiederholen",
                "DJ: aus", "DJ: selten", "DJ: manchmal", "DJ: oft",
                "DJ-Modus: Entdecker", "DJ-Modus: Gleicher Künstler", "DJ-Modus: Brücke",
                "Kopfhörer einstellen",
                "Schlafzeit aus", "Schlafzeit: 15 Minuten", "Schlafzeit: 30 Minuten", "Schlafzeit: 45 Minuten",
                "Schlafzeit: 60 Minuten", "Schlafzeit: 90 Minuten", "Schlafzeit: bis Songende",
                "Gehe zu: Jetzt [Strg+1]", "Gehe zu: Suchen [Strg+2]", "Gehe zu: Alben [Strg+3]", "Gehe zu: Sender [Strg+4]", "Gehe zu: Modi [Strg+5]",
                "Rückblick", "Klangzauber", "Einstellungen öffnen [Strg+,]", "Beenden [Strg+Q]"])
            compare(shown("en"), [
                "Play / pause [Space]", "Next song [Ctrl+Right]", "Previous song [Ctrl+Left]",
                "Louder [Ctrl+Up]", "Quieter [Ctrl+Down]", "Shuffle the queue",
                "Repeat off", "Repeat all", "Repeat song",
                "DJ: off", "DJ: rare", "DJ: sometimes", "DJ: often",
                "DJ mode: explorer", "DJ mode: same artist", "DJ mode: bridge",
                "Set up headphones",
                "Sleep timer off", "Sleep timer: 15 minutes", "Sleep timer: 30 minutes", "Sleep timer: 45 minutes",
                "Sleep timer: 60 minutes", "Sleep timer: 90 minutes", "Sleep timer: until the song ends",
                "Go to: Now playing [Ctrl+1]", "Go to: Search [Ctrl+2]", "Go to: Albums [Ctrl+3]", "Go to: Stations [Ctrl+4]",
                "Go to: Modes [Ctrl+5]",
                "Looking back", "Sound magic", "Open settings [Ctrl+,]", "Quit [Ctrl+Q]"])
        }

        function test_every_shortcut_shown_works() {
            var t = playing()
            // Ctrl+Q is the window's key, not the page's: tst_quit.qml.
            var keyed = Commands.commands({}, "en").filter(function (c) { return !!c.keys && c.id !== "quit" })
            var effects = {
                "Play / pause": function () { return t.app.count("pause") },
                "Next song": function () { return t.app.count("skip") },
                "Previous song": function () { return t.app.count("back") },
                "Louder": function () { return t.app.count("setSetting") },
                "Quieter": function () { return t.app.count("setSetting") },
                "Open settings": function () { return fakeWindow.settingsOpened }
            }
            var tabs = ["Go to: Now playing", "Go to: Search", "Go to: Albums", "Go to: Stations", "Go to: Modes"]
            var after = ["Open settings"]
            compare(keyed.map(function (c) { return c.text }),
                    Object.keys(effects).filter(function (name) { return after.indexOf(name) < 0 }).concat(tabs, after))
            keyed.forEach(function (c) {
                var tab = tabs.indexOf(c.text)
                if (tab >= 0) {
                    t.page.tab = (tab + 1) % tabs.length
                    t.page.forceActiveFocus()
                    press(c.keys)
                    compare(t.page.tab, tab, c.keys)
                    return
                }
                var before = effects[c.text]()
                press(c.keys)
                compare(effects[c.text](), before + 1, c.keys)
            })
        }

        function test_each_tab_entry_opens_its_tab() {
            var t = open()
            var names = ["Now playing", "Search", "Albums", "Stations", "Modes"]
            names.forEach(function (name, tab) {
                t.page.tab = (tab + 1) % names.length
                t.page.forceActiveFocus()
                openPalette(t)
                field(t).text = "go to: " + name
                compare(popup(t).entries.length, 1, name)
                keyClick(Qt.Key_Return)
                tryCompare(t.page, "tab", tab)
                tryVerify(function () { return !popup(t).visible })
            })
        }

        // Each station is a command of its own; the list is asked for with the palette.
        function test_a_station_entry_tunes_and_opens_the_stations() {
            var t = open()
            openPalette(t)
            compare(t.app.count("stations"), 1)
            t.app.stations = JSON.stringify([{ id: "decade:1990", kind: "decade", songs: 20 }])
            field(t).text = "station: 90s"
            compare(popup(t).entries.length, 1)
            keyClick(Qt.Key_Return)
            tryCompare(t.page, "tab", 3)
            compare(t.app.calls.filter(function (c) { return c.kind === "tune" }).map(function (c) { return c.args[0] }),
                    ["decade:1990"])
        }

        function test_the_quit_entry_asks_the_window_to_quit() {
            var t = open()
            var before = fakeWindow.quits
            openPalette(t)
            field(t).text = "quit"
            keyClick(Qt.Key_Return)
            tryCompare(fakeWindow, "quits", before + 1)
        }

        function test_the_tooltips_name_the_shortcuts() {
            var t = playing()
            var tip = function (name) { return findChild(t.page, name).QQC2.ToolTip.text }
            compare(tip("back"), t2("Zurück (Strg+Links)", "Back (Ctrl+Left)"))
            compare(tip("play"), t2("Pause (Leertaste)", "Pause (Space)"))
            compare(tip("skip"), t2("Nächster Song (Strg+Rechts)", "Next song (Ctrl+Right)"))
            compare(tip("shuffle"), t2("Mischen", "Shuffle"))
        }

        function test_the_sleep_menu_offers_the_times_in_order() {
            var t = playing()
            var sleep = findChild(t.page, "sleep")
            sleep.clicked()
            var names = ["sleepOff", "sleep15", "sleep30", "sleep45", "sleep60", "sleep90", "sleepSong"]
            var texts = [t2("Aus", "Off")].concat([15, 30, 45, 60, 90].map(function (m) {
                return t2(m + " Minuten", m + " minutes")
            }), [t2("Bis Songende", "Until the song ends")])
            var items = names.map(function (name) {
                var item = findChild(t.page, name)
                verify(item, name)
                return item
            })
            compare(items.map(function (i) { return i.text }), texts)
            tryVerify(function () { return items[6].visible && items[6].y > items[0].y })
            var tops = items.map(function (i) { return i.y })
            compare(tops, tops.slice().sort(function (a, b) { return a - b }))
        }

        function test_the_tab_bar_names_the_tabs() {
            var t = open()
            compare(findChild(t.page, "tabBar").model,
                    german ? ["Jetzt", "Suchen", "Alben", "Sender", "Modi"]
                           : ["Now playing", "Search", "Albums", "Stations", "Modes"])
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
            var before = fakeWindow.settingsOpened
            openPalette(t)
            field(t).text = "settings"
            keyClick(Qt.Key_Return)
            tryCompare(fakeWindow, "settingsOpened", before + 1)

            // Plasma's style fades it out first.
            tryCompare(popup(t), "visible", false)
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

        function test_the_tempo_commands_show_only_where_the_tempo_can_change() {
            function ids(context) {
                return Commands.commands(context, "en").map(function (c) { return c.id })
                    .filter(function (id) { return id.indexOf("tempo") === 0 })
            }
            compare(ids({}).length, 0)
            compare(ids({ tempo: true }).join(" "), "tempo:faster tempo:slower tempo:normal")
        }

        function test_the_front_is_set_only_while_the_camera_is_on() {
            var t = playing()
            t.app.status = JSON.stringify({ song: null, head: { state: "rests" } })
            compare(popup(t).commands.filter(function (c) { return c.id === "centreHead" }).length, 0)
            t.app.status = JSON.stringify({ song: null, head: { state: "seen", yaw: 5 } })
            openPalette(t)
            field(t).text = t2("Vorn ist hier", "Front is here")
            keyClick(Qt.Key_Return)
            tryVerify(function () { return t.app.count("headWish") === 1 })
        }

        function test_on_speakers_headtracking_is_not_offered() {
            ;[true, false].forEach(function (follow) {
                compare(Tracking.switchable({ dsp: { hearing: "speakers" }, head: { follow: follow } }), undefined)
                compare(Tracking.switchable({ dsp: { hearing: "headphones" }, head: { follow: follow } }), follow)
            })
        }

        function test_headtracking_is_switched_only_where_it_can_be() {
            function ids(context) {
                return Commands.commands(context, "en").map(function (c) { return c.id })
                    .filter(function (id) { return id.indexOf("head") === 0 })
            }
            compare(ids({}).join(" "), "headphones")
            compare(ids({ follow: false }).join(" "), "headphones headFollow:true")
            compare(ids({ follow: true }).join(" "), "headphones headFollow:false")
        }

        function test_the_tempo_commands_do_what_they_say_data() {
            return [
                { tag: "faster", de: "Schneller", en: "Faster", want: "setTempo 115" },
                { tag: "slower", de: "Langsamer", en: "Slower", want: "setTempo 105" },
                { tag: "normal", de: "Normales Tempo", en: "Normal tempo", want: "setTempo 100" }
            ]
        }
        function test_the_tempo_commands_do_what_they_say(row) {
            var t = playing()
            t.app.status = JSON.stringify({ song: { id: "a", title: "A", artist: "B" }, tempo: 110 })
            openPalette(t)
            field(t).text = t2(row.de, row.en)
            keyClick(Qt.Key_Return)
            tryVerify(function () { return t.app.count("setTempo") === 1 })
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), row.want)
        }
    }
}
