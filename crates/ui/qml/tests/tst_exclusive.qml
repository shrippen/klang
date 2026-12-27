import QtQuick
import QtTest
import "../lang.js" as Lang

// The settings row "Exclusive": where it shows, what it sets and what it says when the
// card is open alone or could not be had so.
Item {
    id: root
    width: 900
    // Tall enough that the output card is on the page: a click below the window goes nowhere.
    height: 1200

    QtObject {
        id: fakeWindow
        property int uiStyle: 1
        function closeSettings() {}
        function quit() {}
    }

    TestCase {
        name: "Exclusive"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        readonly property string card: "alsa:front:CARD=USB,DEV=0"
        readonly property var cards: [
            { id: card, name: "USB Audio", exclusive: true },
            { id: "alsa:pipewire", name: "PipeWire Sound Server", exclusive: false }
        ]

        function make(device, sharing, width) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify({ output: { device: device, sharing: sharing } })
            var page = createTemporaryObject(pageMaker, root,
                { app: app, window: fakeWindow, width: width || root.width, height: root.height })
            verify(page, pageMaker.errorString())
            app.outputs = JSON.stringify(cards)
            app.end("outputs", "ok")
            return { app: app, page: page }
        }
        // The player's status: what is open, and why not alone.
        function plays(t, sharing, refused, held, rate, format) {
            t.app.status = JSON.stringify({ notExclusive: refused || null,
                output: { id: card, held: held || "asked", sharing: sharing,
                          rate: rate || 48000, format: format || "i32" } })
        }
        function row(t) { return findChild(t.page, "exclusiveRow") }
        function toggle(t) { return findChild(t.page, "exclusive") }
        function again(t) { return findChild(t.page, "exclusiveAgain") }
        function lastSet(app) {
            var sets = app.calls.filter(function (c) { return c.kind === "setSetting" })
            var last = sets[sets.length - 1]
            return { key: last.args[0], value: JSON.parse(last.args[1]) }
        }

        function test_the_row_shows_for_a_card_or_when_switched_on_data() {
            return [ { tag: "card", device: card, sharing: "shared", shown: true },
                     { tag: "sound server", device: "alsa:pipewire", sharing: "shared", shown: false },
                     { tag: "default", device: null, sharing: "shared", shown: false },
                     { tag: "on, sound server", device: "alsa:pipewire", sharing: "exclusive", shown: true },
                     { tag: "on, default", device: null, sharing: "exclusive", shown: true } ]
        }
        function test_the_row_shows_for_a_card_or_when_switched_on(data) {
            var t = make(data.device, data.sharing)
            var found = row(t)
            verify(found, "no exclusive row")
            compare(found.visible, data.shown)
        }

        function test_the_row_says_what_it_does() {
            var t = make(card, "shared")
            compare(row(t).title, Lang.t("Exklusiv", "Exclusive"))
            compare(row(t).hint, Lang.t("klang benutzt das Gerät allein, ohne Umrechnung durch das System. Andere Programme sind darauf nicht zu hören.",
                                        "klang has the device to itself, without conversion by the system. Other programs are not heard on it."))
            compare(toggle(t).Accessible.name, row(t).title)
            verify(!toggle(t).checked)
        }

        function test_switching_sets_the_value() {
            var t = make(card, "shared")
            mouseClick(toggle(t))
            compare(lastSet(t.app), { key: "output.sharing", value: "exclusive" })
            mouseClick(toggle(t))
            compare(lastSet(t.app), { key: "output.sharing", value: "shared" })
        }

        function test_space_switches_it() {
            var t = make(card, "shared")
            toggle(t).forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(lastSet(t.app), { key: "output.sharing", value: "exclusive" })
        }

        function test_open_alone_says_rate_and_format_data() {
            return [ { tag: "i32", rate: 48000, format: "i32", words: ["48 kHz", "32"] },
                     { tag: "i24", rate: 44100, format: "i24", words: [Lang.t("44,1 kHz", "44.1 kHz"), "24"] },
                     { tag: "i16", rate: 96000, format: "i16", words: ["96 kHz", "16"] },
                     { tag: "f32", rate: 48000, format: "f32", words: ["48 kHz", "32"] } ]
        }
        function test_open_alone_says_rate_and_format(data) {
            var t = make(card, "exclusive")
            plays(t, "exclusive", null, "asked", data.rate, data.format)
            var hint = row(t).hint
            verify(hint.indexOf(Lang.t("Offen mit ", "Open at ")) >= 0, hint)
            data.words.forEach(function (word) { verify(hint.indexOf(word) >= 0, hint) })
            verify(!again(t).visible)
        }

        // Shared, or switched off with the card still closing: nothing of the rate.
        function test_shared_says_nothing_more() {
            var t = make(card, "exclusive")
            plays(t, "shared", null)
            verify(row(t).hint.indexOf("kHz") < 0, row(t).hint)
            verify(!again(t).visible)
            var off = make(card, "shared")
            plays(off, "exclusive", null)
            verify(row(off).hint.indexOf("kHz") < 0, row(off).hint)
        }

        function test_why_it_is_not_open_alone_stays_data() {
            return [ { tag: "busy", refused: "busy", de: "Ein anderes Programm benutzt das Gerät.", en: "Another program is using the device." },
                     { tag: "reserved", refused: "reserved", de: "Ein anderes Programm gibt das Gerät nicht frei.", en: "Another program does not give the device up." },
                     { tag: "no card", refused: "no-card", de: "Dieser Ausgang ist kein eigenes Gerät.", en: "This output is not a device of its own." },
                     { tag: "taken", refused: "taken", de: "Ein anderes Programm wollte das Gerät haben.", en: "Another program wanted the device." },
                     { tag: "other", refused: "failed", de: "Das Gerät ließ sich nicht allein öffnen.", en: "The device did not open for klang alone." } ]
        }
        function test_why_it_is_not_open_alone_stays(data) {
            var t = make(card, "exclusive")
            plays(t, "shared", data.refused)
            var says = Lang.t(data.de, data.en)
            verify(row(t).hint.indexOf(says) >= 0, row(t).hint)
            verify(again(t).visible)
            compare(again(t).text, Lang.t("Noch einmal öffnen", "Open again"))
            waitForRendering(t.page)
            mouseClick(again(t))
            compare(t.app.count("reopenOutput"), 1)
            // It stays until the card is open alone.
            plays(t, "shared", data.refused)
            verify(row(t).hint.indexOf(says) >= 0)
            plays(t, "exclusive", null)
            verify(row(t).hint.indexOf(says) < 0, row(t).hint)
            verify(!again(t).visible)
        }

        // Pulled out: the row above says that it is not there; it is no "not a device".
        function test_a_device_that_is_not_there_gets_no_reason() {
            var t = make("alsa:front:CARD=Gone,DEV=0", "exclusive")
            plays(t, "shared", "no-card", "fallback")
            verify(row(t).hint.indexOf(Lang.t("kein eigenes Gerät", "not a device")) < 0, row(t).hint)
            verify(again(t).visible)
        }

        // Lost, the default stands in: no reason came, the wish is still unmet.
        function test_a_fallback_after_a_loss_is_said() {
            var t = make(card, "exclusive")
            plays(t, "shared", null, "fallback")
            verify(row(t).hint.indexOf(Lang.t("nicht allein öffnen", "did not open")) >= 0, row(t).hint)
            verify(again(t).visible)
        }

        // Shared by the default device is no failure.
        function test_the_default_device_is_said_to_be_shared() {
            var t = make(null, "exclusive")
            plays(t, "shared", null)
            verify(row(t).hint.indexOf(Lang.t("Auf dem Standardgerät spielt klang geteilt.",
                                              "On the default device klang plays shared.")) >= 0, row(t).hint)
            verify(!again(t).visible)
        }

        function test_without_a_player_nothing_is_said_of_the_output() {
            var t = make(card, "exclusive")
            t.app.ready = false
            t.app.connection = JSON.stringify({ player: { state: "failed" } })
            plays(t, "shared", "busy")
            verify(row(t).hint.indexOf(Lang.t("benutzt das Gerät.", "is using the device.")) < 0, row(t).hint)
            verify(!again(t).visible)
        }

        function test_the_button_takes_the_keyboard() {
            var t = make(card, "exclusive")
            plays(t, "shared", "busy")
            again(t).forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(t.app.count("reopenOutput"), 1)
        }

        // "Always convert": the card keeps one rate. Only with "Exclusive" on.
        function rates(t) { return findChild(t.page, "ratesRow") }
        function always(t) { return findChild(t.page, "alwaysConvert") }
        function follows(rates) {
            var t = make(card, "exclusive")
            t.app.settings = JSON.stringify({ output: { device: card, sharing: "exclusive", rates: rates } })
            return t
        }

        function test_always_convert_shows_only_while_exclusive_is_on() {
            verify(!rates(make(card, "shared")).visible)
            var t = make(card, "exclusive")
            verify(rates(t).visible)
            compare(rates(t).title, Lang.t("Immer umrechnen", "Always convert"))
            compare(rates(t).hint, Lang.t("Aus: Das Gerät wechselt mit jedem Song auf dessen Abtastrate, mit einer kurzen Pause, wenn sie sich ändert. An: ohne Pause, alles in einer Rate.",
                                          "Off: the device takes each song's sample rate, with a short pause when it changes. On: no pause, everything at one rate."))
            compare(always(t).Accessible.name, rates(t).title)
            verify(!always(t).checked, "off unless set")
            verify(follows("fixed").page)
            verify(always(follows("fixed")).checked)
        }

        function test_always_convert_sets_the_value() {
            var t = make(card, "exclusive")
            waitForRendering(t.page)
            mouseClick(always(t))
            compare(lastSet(t.app), { key: "output.rates", value: "fixed" })
            mouseClick(always(t))
            compare(lastSet(t.app), { key: "output.rates", value: "follow" })
            always(t).forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(lastSet(t.app), { key: "output.rates", value: "fixed" })
        }

        // Narrow, the row keeps within the page.
        function test_nothing_overflows_a_narrow_page() {
            var t = make(card, "exclusive", 360)
            plays(t, "shared", "reserved")
            var found = row(t)
            waitForRendering(t.page)
            var parts = [found, toggle(t), again(t), rates(t), always(t)]
            parts.forEach(function (part) {
                var at = part.mapToItem(t.page, 0, 0)
                verify(at.x >= 0 && at.x + part.width <= t.page.width + 0.5,
                       part + " ends at " + (at.x + part.width))
            })
        }
    }
}
