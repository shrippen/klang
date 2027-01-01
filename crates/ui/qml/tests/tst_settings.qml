import QtQuick
import QtTest
import "../lang.js" as Lang

// The settings page: the transfer row sets `transcode`, the connect button connects anew.
Item {
    id: root
    width: 900
    height: 700

    QtObject {
        id: fakeWindow
        property int closed: 0
        property int quits: 0
        function closeSettings() { closed++ }
        function quit() { quits++ }
    }

    TestCase {
        name: "Settings"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        function make(settings) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify(settings)
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            return { app: app, page: page }
        }
        function find(item, name) {
            if (item.objectName === name) {
                return item
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                var found = find(kids[i], name)
                if (found) {
                    return found
                }
            }
            return null
        }

        function connectButton(item) {
            if (item.busy !== undefined && (item.text === "Connect" || item.text === "Verbinden")) {
                return item
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                var found = connectButton(kids[i])
                if (found) {
                    return found
                }
            }
            return null
        }

        function test_the_radio_list_is_explained_until_agreed_and_can_be_taken_back() {
            var t = make({ "radio-browser": false })
            var consent = findChild(t.page, "radioConsent")
            var row = findChild(t.page, "radioRow")
            verify(consent.visible && !row.visible)

            t.app.settings = JSON.stringify({ "radio-browser": true })
            verify(!consent.visible && row.visible)
            verify(row.hint.indexOf("Radio Browser") >= 0, row.hint)
            var toggle = findChild(row, "radioSwitch")
            verify(toggle.checked)
            toggle.toggle()
            toggle.toggled()
            compare(t.app.calls.filter(function (c) { return c.kind === "setSetting" }).pop().args, ["radio-browser", "false"])
        }

        function test_connect_connects_anew() {
            var t = make({})
            var button = connectButton(t.page)
            verify(button)
            button.clicked()
            compare(t.app.count("reconnect"), 1)
        }

        function test_the_back_button_and_escape_lead_back() {
            var t = make({})
            var before = fakeWindow.closed
            var back = findChild(t.page, "goBack")
            verify(back, "no back button")
            mouseClick(back)
            compare(fakeWindow.closed, before + 1)
            t.page.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            compare(fakeWindow.closed, before + 2)
        }

        // The last thing on the page; a line says what closing the window does instead.
        function test_quit_ends_klang() {
            var t = make({})
            var button = find(t.page.contentItem, "quit") || findChild(t.page, "quit")
            verify(button, "no quit button")
            var before = fakeWindow.quits
            button.clicked()
            compare(fakeWindow.quits, before + 1)
            var hint = findChild(t.page, "quitHint")
            verify(hint && hint.text.length > 0)
        }

        // Every item under `item` for which `want` answers true.
        function all(item, want, found) {
            if (want(item)) {
                found.push(item)
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                all(kids[i], want, found)
            }
            return found
        }
        function rowOf(page, title) {
            return all(page.contentItem, function (i) { return i.isSetting === true && i.title === title }, [])[0]
        }
        function cards(page) {
            return all(page.contentItem, function (i) { return i.settingGroup === true }, [])
        }
        function marks(row) {
            return all(row, function (i) { return i.visible && (i.text === "✕" || i.text === "✓") }, [])
        }

        function test_smart_loudness_is_the_fourth_choice() {
            var t = make({ loudness: "smart" })
            var row = rowOf(t.page, Lang.t("Lautheit angleichen", "Level loudness"))
            verify(row.hint.indexOf("Smart") >= 0, "hint: " + row.hint)
            var choice = all(row, function (i) { return i.model !== undefined && i.currentIndex !== undefined }, [])[0]
            compare(choice.model.length, 4)
            compare(choice.currentIndex, 3)
            choice.activated(1)
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), "setSetting loudness,\"track\"")
        }

        function test_a_server_state_sits_in_its_address_row_data() {
            return [ { tag: "navidrome", key: "navidrome", title: "Navidrome", old: Lang.t("Navidrome-Status", "Navidrome status") },
                     { tag: "audiomuse", key: "audiomuse", title: "AudioMuse-AI", old: Lang.t("AudioMuse-Status", "AudioMuse status") } ]
        }
        function test_a_server_state_sits_in_its_address_row(data) {
            var t = make({})
            var state = {}
            state[data.key] = { state: "failed", problem: "unreachable" }
            t.app.connection = JSON.stringify(state)
            var row = rowOf(t.page, data.title)
            verify(row.hint.indexOf(Lang.t("Keine Antwort", "No answer")) >= 0, "hint: " + row.hint)
            compare(marks(row).length, 1)
            compare(marks(row)[0].text, "✕")
            verify(!rowOf(t.page, data.old), "the status row is still there")
        }

        // Over http others can read along; where the server leads to https, one press takes it.
        function test_http_is_told_and_https_offered() {
            var t = make({ navidrome: { url: "http://music.lan" } })
            var row = findChild(t.page, "readable")
            var take = findChild(t.page, "takeHttps")
            compare(row.visible, false)

            t.app.connection = JSON.stringify({ navidrome: { state: "ok", readable: "http://music.lan", https: null } })
            compare(row.visible, true)
            compare(take.visible, false)

            t.app.connection = JSON.stringify({ navidrome: { state: "ok", readable: "http://music.lan", https: "https://music.lan" } })
            compare(take.visible, true)
            verify(row.hint.indexOf("https://music.lan") >= 0, row.hint)
            take.clicked()
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), "setSetting navidrome.url,\"https://music.lan\"")

            // Another server was typed and not asked yet: nothing is known of it.
            t.app.settings = JSON.stringify({ navidrome: { url: "http://other.lan" } })
            compare(row.visible, false)

            // Its address is another now; whether it answers, "Connect" tells.
            t.app.settings = JSON.stringify({ navidrome: { url: "https://music.lan" } })
            compare(row.visible, false)
        }

        function test_the_secrets_name_the_key_store() {
            var t = make({})
            var store = Lang.t("Schlüsselspeicher", "key store")
            var password = rowOf(t.page, Lang.t("Passwort", "Password"))
            var token = rowOf(t.page, Lang.t("AudioMuse-Token", "AudioMuse token"))
            verify(password.hint.indexOf(store) >= 0, password.hint)
            verify(token.hint.indexOf(store) >= 0, token.hint)
        }

        // Two columns: each stacks its own cards without a hole, about equal in height.
        function test_each_column_stacks_its_own_cards() {
            var t = make({})
            t.page.width = 1200
            var gap = 0
            tryVerify(function () { return cards(t.page)[0].width < 700 && cards(t.page)[0].height > 100 })
            waitForRendering(t.page)
            var columns = {}
            cards(t.page).forEach(function (card) {
                var at = card.mapToItem(t.page.contentItem, 0, 0)
                var x = Math.round(at.x)
                columns[x] = (columns[x] || []).concat([{ top: at.y, bottom: at.y + card.height, title: card.title }])
            })
            var keys = Object.keys(columns)
            compare(keys.length, 2)
            var ends = keys.map(function (key) {
                var column = columns[key].sort(function (a, b) { return a.top - b.top })
                for (var i = 1; i < column.length; i++) {
                    var hole = column[i].top - column[i - 1].bottom
                    gap = gap || hole
                    fuzzyCompare(hole, gap, 1, "hole above " + column[i].title)
                }
                return column[column.length - 1].bottom
            })
            verify(Math.abs(ends[0] - ends[1]) < 0.25 * Math.max(ends[0], ends[1]), "columns end at " + ends)
        }

        function test_one_column_keeps_the_order() {
            var t = make({})
            var order = cards(t.page).map(function (card) { return { y: card.mapToItem(t.page.contentItem, 0, 0).y, title: card.title } })
                .sort(function (a, b) { return a.y - b.y }).map(function (c) { return c.title })
            compare(order, [Lang.t("Bibliothek", "Library"), Lang.t("Ausgabe", "Output"), Lang.t("Klang", "Sound"),
                Lang.t("Kopfhörer", "Headphones"), "Equalizer", Lang.t("Übergänge", "Transitions"), Lang.t("Meldungen", "Notifications"), Lang.t("Haptik", "Haptics"),
                "Milkdrop", Lang.t("Darstellung", "Look")])
        }

        // The device row asks for the list as the page opens, and again on the button.
        function outputs(t, list) {
            t.app.outputs = JSON.stringify(list)
            t.app.end("outputs", "ok")
        }
        function lastSet(app) {
            var sets = app.calls.filter(function (c) { return c.kind === "setSetting" })
            var last = sets[sets.length - 1]
            return { key: last.args[0], value: JSON.parse(last.args[1]) }
        }
        function labels(box) {
            return box.model.map(function (c) { return c.label })
        }
        readonly property var cards_: [
            { id: "alsa:hw:CARD=1,DEV=0", name: "ALC1220 Analog" },
            { id: "alsa:null", name: "Discard all samples" },
            { id: "alsa:front:CARD=Generic,DEV=0", name: "ALC1220 Analog" },
            { id: "alsa:pipewire", name: "PipeWire Sound Server" },
            { id: "alsa:hdmi:CARD=NVidia,DEV=0", name: "HDMI 0" }
        ]

        function test_the_devices_load_as_the_page_opens_and_on_the_button() {
            var t = make({})
            compare(t.app.count("outputs"), 1)
            findChild(t.page, "devicesAnew").clicked()
            compare(t.app.count("outputs"), 2)
        }

        function test_the_default_comes_first_and_the_silent_device_is_not_offered() {
            var t = make({ output: { device: null } })
            outputs(t, cards_)
            var box = findChild(t.page, "device")
            compare(box.currentIndex, 0)
            compare(box.model.map(function (c) { return c.id }), [null, "alsa:pipewire",
                "alsa:hdmi:CARD=NVidia,DEV=0", "alsa:front:CARD=Generic,DEV=0", "alsa:hw:CARD=1,DEV=0"])
            compare(labels(box)[3], "ALC1220 Analog · " + Lang.t("Front", "front"))
            compare(labels(box)[4], "ALC1220 Analog · " + Lang.t("direkt", "direct"))
        }

        function test_a_chosen_device_is_saved_and_the_default_as_null() {
            var t = make({ output: { device: null } })
            outputs(t, cards_)
            var box = findChild(t.page, "device")
            box.activated(1)
            compare(lastSet(t.app), { key: "output.device", value: "alsa:pipewire" })
            t.app.settings = JSON.stringify({ output: { device: "alsa:pipewire" } })
            box.activated(0)
            compare(lastSet(t.app), { key: "output.device", value: null })
        }

        // klang plays on `id`; `held` "fallback": not on the chosen one.
        function playsOn(t, id, held) {
            t.app.status = JSON.stringify({ output: { id: id, held: held } })
        }
        function outputRow(t) {
            return rowOf(t.page, Lang.t("Ausgabegerät", "Output device"))
        }
        function back(t) {
            return findChild(t.page, "backToDevice")
        }

        function test_playing_on_the_chosen_device_says_nothing() {
            var t = make({ output: { device: "alsa:pipewire" } })
            playsOn(t, "alsa:pipewire", "asked")
            outputs(t, cards_)
            compare(outputRow(t).hint, "")
            verify(!back(t).visible)
        }

        // A test run plays on KLANG_DEVICE whatever is chosen: nothing is missed.
        function test_a_device_of_the_environment_says_nothing() {
            var t = make({ output: { device: "alsa:hw:CARD=9,DEV=0" } })
            playsOn(t, "alsa:null", "asked")
            outputs(t, cards_)
            compare(outputRow(t).hint, "")
            verify(!back(t).visible)
        }

        function test_a_device_that_is_gone_is_said() {
            var t = make({ output: { device: "alsa:hw:CARD=9,DEV=0" } })
            playsOn(t, "alsa:default", "fallback")
            compare(outputRow(t).hint, "", "before the list came")
            outputs(t, cards_)
            compare(outputRow(t).hint, Lang.t("Das gewählte Gerät ist nicht da, klang spielt auf dem Standardgerät.",
                                              "The chosen device is not there, klang plays on the default device."))
            verify(!back(t).visible)
            var box = findChild(t.page, "device")
            compare(box.model[box.currentIndex].id, "alsa:hw:CARD=9,DEV=0")
        }

        // Plugged in again: klang stays where it is until asked.
        function test_a_device_that_is_back_is_offered() {
            var t = make({ output: { device: "alsa:pipewire" } })
            playsOn(t, "alsa:default", "fallback")
            outputs(t, cards_)
            compare(outputRow(t).hint, Lang.t("klang spielt noch auf dem Standardgerät.",
                                              "klang still plays on the default device."))
            verify(back(t).visible)
            compare(back(t).text, Lang.t("Zurück zu PipeWire Sound Server", "Back to PipeWire Sound Server"))
            compare(t.app.count("reopenOutput"), 0)
            back(t).clicked()
            compare(t.app.count("reopenOutput"), 1)
        }

        // The chosen one did not open: the one before plays on, by its name.
        function test_the_device_klang_plays_on_is_named() {
            var t = make({ output: { device: "alsa:pipewire" } })
            playsOn(t, "alsa:hdmi:CARD=NVidia,DEV=0", "fallback")
            outputs(t, cards_)
            compare(outputRow(t).hint, Lang.t("klang spielt noch auf HDMI 0.", "klang still plays on HDMI 0."))
        }

        // Pulled while the settings are open: the old list still has it.
        function test_a_lost_device_asks_for_the_list_again() {
            var t = make({ output: { device: "alsa:pipewire" } })
            playsOn(t, "alsa:pipewire", "asked")
            outputs(t, cards_)
            compare(t.app.count("outputs"), 1)
            playsOn(t, "alsa:default", "fallback")
            compare(t.app.count("outputs"), 2)
        }

        // Without a player nothing plays anywhere.
        function test_a_device_missing_without_a_player_is_said() {
            var t = make({ output: { device: "alsa:hw:CARD=9,DEV=0" } })
            t.app.ready = false
            outputs(t, cards_)
            var gone = Lang.t("Das gewählte Gerät ist nicht da.", "The chosen device is not there.")
            compare(outputRow(t).hint.split("\n")[0], gone)
        }

        // Lost three times in a row the player gives up: nothing sounds until asked.
        function test_a_player_without_any_device_says_so_data() {
            return [{ tag: "listed", chosen: "alsa:pipewire" }, { tag: "default", chosen: null },
                    { tag: "gone", chosen: "alsa:hw:CARD=9,DEV=0" }]
        }
        function test_a_player_without_any_device_says_so(data) {
            var t = make({ output: { device: data.chosen } })
            t.app.status = JSON.stringify({ output: null })
            outputs(t, cards_)
            verify(outputRow(t).hint.indexOf(Lang.t("klang spielt gerade auf keinem Gerät.", "klang plays on no device right now.")) >= 0,
                   outputRow(t).hint)
            verify(back(t).visible)
            compare(back(t).text, Lang.t("Noch einmal öffnen", "Open again"))
            back(t).clicked()
            compare(t.app.count("reopenOutput"), 1)
        }

        // The status of the player before is still there.
        function test_a_player_that_did_not_open_plays_on_nothing() {
            var t = make({ output: { device: "alsa:pipewire" } })
            playsOn(t, "alsa:default", "fallback")
            t.app.ready = false
            t.app.connection = JSON.stringify({ player: { state: "failed" } })
            outputs(t, cards_)
            compare(outputRow(t).hint, Lang.t("Gilt nach „Verbinden“.", "Applies after “Connect”."))
            verify(!back(t).visible)
        }

        function test_a_device_not_offered_is_named_too_data() {
            return [{ tag: "silent", id: "alsa:null", name: "Discard all samples" },
                    { tag: "not listed", id: "alsa:hw:CARD=7,DEV=0", name: "alsa:hw:CARD=7,DEV=0" }]
        }
        function test_a_device_not_offered_is_named_too(data) {
            var t = make({ output: { device: "alsa:pipewire" } })
            playsOn(t, data.id, "fallback")
            outputs(t, cards_)
            compare(outputRow(t).hint, Lang.t("klang spielt noch auf ", "klang still plays on ") + data.name + ".")
        }

        // Plugged in again: the setting is the same, the sound is still elsewhere.
        function test_the_same_device_chosen_again_is_opened_anew() {
            var t = make({ output: { device: "alsa:pipewire" } })
            outputs(t, cards_)
            findChild(t.page, "device").activated(1)
            compare(t.app.count("reopenOutput"), 1)
            compare(t.app.count("setSetting"), 0)
        }

        function test_without_a_player_a_device_waits_for_connect() {
            var t = make({ output: { device: null } })
            var says = Lang.t("Verbinden", "Connect")
            t.app.ready = false
            t.app.connection = JSON.stringify({ player: { state: "ok" } })
            verify(outputRow(t).hint.indexOf(says) < 0, outputRow(t).hint)
            t.app.connection = JSON.stringify({ player: { state: "failed" } })
            verify(outputRow(t).hint.indexOf(says) >= 0, "nothing said")
        }

        // The yes to a readable sign-in shows where it was given, and is taken back.
        function test_a_plain_sign_in_is_taken_back() {
            var none = make({ navidrome: { url: "http://a.lan", "plain-login": "" } })
            verify(!find(none.page, "plainLogin").visible)

            var t = make({ navidrome: { url: "http://b.lan", "plain-login": "http://a.lan" } })
            var row = find(t.page, "plainLogin")
            verify(row.visible)
            verify(row.hint.indexOf("http://a.lan") >= 0, row.hint)
            find(t.page, "plainLoginOff").clicked()
            var set = t.app.calls.filter(function (call) { return call.kind === "setSetting" })
            compare(set.length, 1)
            compare(set[0].args, ["navidrome.plain-login", JSON.stringify("")])
        }

        // The yes for the plays has its own row, and is taken back by itself.
        function test_the_yes_for_the_plays_is_taken_back() {
            var none = make({ navidrome: { url: "http://a.lan" } })
            verify(!find(none.page, "plainLoginPlays").visible)

            var t = make({ navidrome: { url: "http://a.lan", "plain-login-plays": "http://a.lan" } })
            verify(!find(t.page, "plainLogin").visible)
            var row = find(t.page, "plainLoginPlays")
            verify(row.visible)
            verify(row.hint.indexOf("http://a.lan") >= 0, row.hint)
            verify(row.hint.indexOf(Lang.t("Nachmelden", "reported again")) > 0, row.hint)
            compare(row.hint.indexOf(Lang.t("Modi", "modes")), -1, row.hint)
            find(t.page, "plainLoginPlaysOff").clicked()
            var set = t.app.calls.filter(function (call) { return call.kind === "setSetting" })
            compare(set.length, 1)
            compare(set[0].args, ["navidrome.plain-login-plays", JSON.stringify("")])
        }

        // Navidrome away, the player open: the choice applies at once.
        function test_an_open_player_without_navidrome_takes_a_device_at_once() {
            var t = make({ output: { device: null } })
            t.app.ready = false
            t.app.connection = JSON.stringify({ navidrome: { state: "failed" }, player: { state: "ok" } })
            compare(outputRow(t).hint, "")
        }

        function test_the_silent_device_is_shown_when_set() {
            var t = make({ output: { device: "alsa:null" } })
            outputs(t, cards_)
            var box = findChild(t.page, "device")
            compare(box.model[box.currentIndex].id, "alsa:null")
            var row = rowOf(t.page, Lang.t("Ausgabegerät", "Output device"))
            verify(row.hint.indexOf(Lang.t("ist nicht da", "is not there")) < 0, row.hint)
        }

        function test_a_missing_transcode_shows_original() {
            var t = make({})
            compare(find(t.page, "transfer").currentIndex, 0)
        }

        function test_the_saved_transcode_is_shown() {
            var t = make({ transcode: { format: "mp3", kbps: 320 } })
            compare(find(t.page, "transfer").currentIndex, 3)
        }

        function test_a_transcode_not_offered_shows_no_choice() {
            var t = make({ transcode: { format: "opus", kbps: 96 } })
            compare(find(t.page, "transfer").currentIndex, -1)
        }

        function test_a_choice_sets_the_transcode() {
            var t = make({})
            find(t.page, "transfer").select(2)
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind, "setSetting")
            compare(call.args[0], "transcode")
            compare(JSON.parse(call.args[1]), { format: "opus", kbps: 192 })
        }

        function test_the_tempo_button_is_off_until_switched_on() {
            var t = make({})
            var toggle = findChild(t.page, "tempoButton")
            verify(toggle)
            verify(!toggle.checked)
            toggle.toggle()
            toggle.toggled()
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), "setSetting tempo-button,true")
        }
    }
}
