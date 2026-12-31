import QtQuick
import QtTest
import Kante
import "../troubles.js" as Troubles
import "states.js" as States
import "../lang.js" as Lang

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
            tryCompare(field, "activeFocus", true)
            keyClick(Qt.Key_A, Qt.ControlModifier)
            for (var i = 0; i < text.length; i++) {
                keyClick(text[i])
            }
        }

        // Every `property` of the items under `item` that are seen, joined.
        function said_by(item, property) {
            var words = item.visible && item[property] ? String(item[property]) + "\n" : ""
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                words += said_by(kids[i], property)
            }
            return words
        }
        function part_of(t, name) {
            var found = findChild(page(t), name)
            verify(found, name)
            return found
        }

        function test_the_address_has_the_focus() {
            var t = fresh(0)
            tryCompare(part_of(t, "address"), "activeFocus", true)
        }

        function test_the_fields_have_names() {
            var t = fresh(0)
            var names = ["address", "user", "password"].map(function (name) { return part_of(t, name).Accessible.name })
            verify(names.every(function (name) { return name !== "" }), JSON.stringify(names))
        }

        function test_an_address_fits_its_field_data() {
            return [{ tag: "broad", width: 1100 }, { tag: "narrow", width: 460 }]
        }
        function test_an_address_fits_its_field(data) {
            var t = fresh(data.width)
            var welcome = part_of(t, "welcome")
            tryVerify(function () { return welcome.width > 0 })
            var names = ["address", "user", "password"]
            for (var i = 0; i < names.length; i++) {
                tryVerify(function () { return part_of(t, names[i]).width >= KanteStyle.unit(280) }, 1000,
                          names[i] + " " + part_of(t, names[i]).width)
            }
        }

        function test_connect_with_no_address_says_so() {
            var t = fresh(0)
            var welcome = part_of(t, "welcome")
            var missing = /No address set|Keine Adresse eingetragen/
            verify(!missing.test(said_by(welcome, "hint")), "said before anything was done")
            mouseClick(part_of(t, "connect"))
            compare(t.app.count("reconnect"), 1)
            tryVerify(function () { return missing.test(said_by(welcome, "hint")) })
        }

        function test_without_a_key_store_the_password_says_how_long() {
            var said_so = /until klang ends|bis klang beendet/
            var t = fresh(0)
            var welcome = part_of(t, "welcome")
            verify(!said_so.test(said_by(welcome, "hint")))
            t.app.connection = JSON.stringify({ navidrome: { state: "failed", problem: "missing" }, keyless: true })
            tryVerify(function () { return said_so.test(said_by(welcome, "hint")) })
        }

        // A file that was not taken over: no greeting, but the reason and the file.
        function test_a_file_not_read_is_told_data() {
            var path = "/home/x/.config/klang/settings.yaml"
            return [
                { tag: "typo", kind: "unread", why: path + ": not valid settings at line 3, column 9",
                  reason: /line 3|Zeile 3/ },
                { tag: "password", kind: "held", why: "key store: no key store", reason: /KWallet/ }
            ]
        }
        function test_a_file_not_read_is_told(data) {
            var path = "/home/x/.config/klang/settings.yaml"
            var t = start("jetzt", {}, { ready: false, connection: JSON.stringify({
                navidrome: { state: "failed", problem: "unread" }, file: { kind: data.kind, path: path, why: data.why } }) })
            tryVerify(function () { return page(t) !== null })
            compare(part_of(t, "welcome").visible, false)
            var banner = part_of(t, "trouble")
            tryCompare(banner, "visible", true)
            verify(banner.text.indexOf(path) >= 0, banner.text)
            verify(data.reason.test(banner.text), banner.text)
            verify(/[Nn]othing is saved|[Nn]ichts wird gespeichert/.test(banner.text), banner.text)
            // "Connect" reads it anew: no new start.
            verify(/Verbinden|Connect/.test(banner.text), banner.text)
            verify(!/\+Q/.test(banner.text), banner.text)

            // Closed, it comes back where a change is not saved.
            banner.visible = false
            t.app.troubleChanged()
            tryCompare(banner, "visible", true)
        }

        // A field left as it was sends nothing: an empty one would else remove a secret.
        function test_a_field_left_unchanged_sends_nothing() {
            var t = fresh(0)
            var names = ["address", "user", "password"]
            for (var i = 0; i < names.length; i++) {
                part_of(t, names[i]).forceActiveFocus()
                keyClick(Qt.Key_Tab)
            }
            compare(t.app.count("setSetting"), 0)

            part_of(t, "password").forceActiveFocus()
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Tab)
            compare(t.app.count("setSetting"), 1)
        }

        property Component settingsMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        function test_the_token_field_without_a_key_store() {
            var app = createTemporaryObject(fakeMaker, host, {
                connection: JSON.stringify({ keyless: true }) })
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            verify(settings, settingsMaker.errorString())
            var token = findChild(settings, "token")
            verify(token, "no token field")
            token.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            compare(app.count("setSetting"), 0)
            verify(/No key store answers|Kein Schlüsselspeicher antwortet/.test(said_by(settings.contentItem, "hint")), said_by(settings.contentItem, "hint"))
            verify(/until klang ends|bis klang beendet/.test(said_by(settings.contentItem, "hint")),
                   said_by(settings.contentItem, "hint"))
        }

        property Component stateMaker: Qt.createComponent(Qt.resolvedUrl("../LoadState.qml"))

        function held(why) {
            return JSON.stringify({ keyless: true, file: { kind: "held", path: "/x/settings.yaml", why: why } })
        }

        property Component bannerMaker: Qt.createComponent(Qt.resolvedUrl("../TroubleMessage.qml"))

        // The consent to Radio Browser is withdrawn while the server is away: the change tells
        // the server's reason, and that the no will not last must be said all the same.
        function test_a_withdrawn_consent_is_said_to_be_unsaved() {
            var app = createTemporaryObject(fakeMaker, host, { connection: held("key store: none") })
            var banner = createTemporaryObject(bannerMaker, host, { app: app })
            app.trouble = States.AWAY
            verify(/nothing is saved|nichts wird gespeichert/.test(banner.text), banner.text)
            verify(/does not answer|antwortet nicht/.test(banner.text), banner.text)
        }

        // Every page has a banner of its own: what was closed on one stays closed on the next.
        function test_a_closed_banner_stays_closed_on_another_page() {
            var app = createTemporaryObject(fakeMaker, host, { trouble: "Song: gone" })
            var first = createTemporaryObject(bannerMaker, host, { app: app })
            tryCompare(first, "visible", true)
            first.visible = false

            var next = createTemporaryObject(bannerMaker, host, { app: app })
            wait(50)
            compare(next.visible, false)
            // Told again, and other words.
            app.troubleChanged()
            tryCompare(next, "visible", true)
            next.visible = false
            app.trouble = "Other: gone"
            tryCompare(next, "visible", true)
        }

        function test_why_nothing_loads_is_said_data() {
            return States.rows
        }
        function test_why_nothing_loads_is_said(row) {
            var connection = JSON.stringify(row.connection)
            var german = /antwortet|lehnt|Schlüsselspeicher|Noch kein Server|Einstellungsdatei/
            verify(german.test(Troubles.told(row.trouble, connection, true)), Troubles.told(row.trouble, connection, true))
            verify(german.test(Troubles.told(row.load, connection, true)), Troubles.told(row.load, connection, true))

            var app = createTemporaryObject(fakeMaker, host, { connection: connection })
            var state = createTemporaryObject(stateMaker, host, { app: app })
            var banner = createTemporaryObject(bannerMaker, host, { app: app })
            state.request = 1
            app.trouble = row.trouble
            app.loaded(1, "catalog", "failed", row.load)

            var missing = row.connection.navidrome.problem === "missing"
            var said = said_by(state, missing ? "title" : "text")
            var wanted = missing ? Lang.t("Noch kein Server", "No server yet")
                : Troubles.told(row.load, connection, Lang.de)
            verify(wanted !== "" && said.toUpperCase().indexOf(wanted.toUpperCase()) >= 0, said)

            // A first start: the greeting says it, not the banner.
            var greets = row.trouble === States.SET_UP && !row.connection.file
            compare(banner.visible, !greets)
            verify(greets || banner.text !== "", row.tag)
            // A file that is not written: always said, beside the server's reason.
            var unsaved = /[Nn]othing is saved|[Nn]ichts wird gespeichert/g
            compare((banner.text.match(unsaved) || []).length, row.connection.file ? 1 : 0, banner.text)
        }

        // Typed and emptied before the first is reported back: both go.
        function test_an_emptied_secret_is_sent_data() {
            return [{ tag: "password", field: "password" }, { tag: "token", field: "token" }]
        }
        function test_an_emptied_secret_is_sent(data) {
            var app = createTemporaryObject(fakeMaker, host)
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            var field = findChild(settings, data.field)
            verify(field, data.field)
            field.forceActiveFocus()
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Tab)
            field.forceActiveFocus()
            field.selectAll()
            keyClick(Qt.Key_Delete)
            keyClick(Qt.Key_Tab)
            var sets = app.calls.filter(function (c) { return c.kind === "setSetting" })
            compare(sets.map(function (c) { return c.args[1] }).join(" "), '"x" ""')
        }

        function fieldRows() {
            return [{ tag: "address", group: "navidrome", key: "url" }, { tag: "user", group: "navidrome", key: "user" },
                    { tag: "password", group: "navidrome", key: "password" }, { tag: "muse", group: "audiomuse", key: "url" },
                    { tag: "token", group: "audiomuse", key: "token" }]
        }
        function reported(data, value, read) {
            var settings = { read: read }
            settings[data.group] = {}
            settings[data.group][data.key] = value
            return JSON.stringify(settings)
        }
        function sent(app) {
            return app.calls.filter(function (c) { return c.kind === "setSetting" }).map(function (c) { return c.args[1] }).join(" ")
        }

        // "Connect" read file and key store: what is typed meanwhile is neither replaced nor
        // glued to what was read.
        function test_what_is_typed_is_not_replaced_data() { return fieldRows() }
        function test_what_is_typed_is_not_replaced(data) {
            var app = createTemporaryObject(fakeMaker, host)
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            var field = findChild(settings, data.tag)
            field.forceActiveFocus()
            keyClick(Qt.Key_A)
            app.settings = reported(data, "kept", 1)
            compare(field.text, "a")
            keyClick(Qt.Key_B)
            keyClick(Qt.Key_Tab)
            compare(sent(app), '"ab"')
        }

        // Read into a field with the focus: what is typed next takes its place.
        function test_typing_replaces_what_was_read_data() { return fieldRows() }
        function test_typing_replaces_what_was_read(data) {
            var app = createTemporaryObject(fakeMaker, host)
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            var field = findChild(settings, data.tag)
            field.forceActiveFocus()
            app.settings = reported(data, "kept", 1)
            compare(field.text, "kept")
            keyClick(Qt.Key_B)
            keyClick(Qt.Key_Tab)
            compare(sent(app), '"b"')
        }

        // Two texts sent, both reported late, one after the other: typing goes on at the end.
        function test_a_late_report_selects_nothing_data() { return fieldRows() }
        function test_a_late_report_selects_nothing(data) {
            var app = createTemporaryObject(fakeMaker, host)
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            var field = findChild(settings, data.tag)
            field.forceActiveFocus()
            keyClick(Qt.Key_A)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_B)
            keyClick(Qt.Key_Return)
            app.settings = reported(data, "a", 0)
            app.settings = reported(data, "ab", 0)
            keyClick(Qt.Key_C)
            compare(field.text, "abc")
        }

        // Typed, sent and dropped by the service: the field shows it, and the same text goes
        // again.
        function test_a_dropped_text_leaves_the_field_data() { return fieldRows() }
        function test_a_dropped_text_leaves_the_field(data) {
            var app = createTemporaryObject(fakeMaker, host)
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            var field = findChild(settings, data.tag)
            field.forceActiveFocus()
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Tab)
            app.settings = reported(data, "", 1)
            compare(field.text, "")
            field.forceActiveFocus()
            keyClick(Qt.Key_X)
            keyClick(Qt.Key_Tab)
            compare(sent(app), '"x" "x"')
        }

        function test_the_settings_fields_have_their_names() {
            var app = createTemporaryObject(fakeMaker, host)
            var settings = createTemporaryObject(settingsMaker, host, { app: app, width: 600, height: 600 })
            compare(findChild(settings, "muse").Accessible.name, "AudioMuse-AI")
            verify(findChild(settings, "token").Accessible.name !== "")
        }

        // The file's banner, closed, comes back for a change that is not saved, for nothing else.
        function test_the_files_banner_stays_closed() {
            var t = start("jetzt", {}, { ready: false, connection: held("key store: none") })
            tryVerify(function () { return page(t) !== null })
            var banner = part_of(t, "trouble")
            tryCompare(banner, "visible", true)
            banner.visible = false

            t.app.trouble = "Song: gone"
            tryCompare(banner, "visible", true)
            banner.visible = false
            wait(50)
            compare(banner.visible, false)

            // A change not saved, with nothing wrong at the server.
            t.app.trouble = ""
            tryCompare(banner, "visible", true)
            verify(/credentials|Zugangsdaten/.test(banner.text), banner.text)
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

        property Component miniMaker: Qt.createComponent(Qt.resolvedUrl("../MiniPlayer.qml"))

        function test_the_miniplayer_says_that_there_is_no_server() {
            var app = createTemporaryObject(fakeMaker, host, {
                connection: JSON.stringify({ navidrome: { state: "failed", problem: "missing" } }) })
            var mini = createTemporaryObject(miniMaker, host, { app: app })
            verify(mini, miniMaker.errorString())
            var said = findChild(mini, "nothing").text.toUpperCase()
            verify(said === "NO SERVER YET" || said === "NOCH KEIN SERVER", said)
        }

        function test_the_services_sentences() {
            var store = "The password needs a key store, such as KWallet or GNOME Keyring; none answers. "
                + "Unlock it, then press Connect in the settings."
            compare(Troubles.told(store, "{}", false), store)
            verify(Troubles.told(store, "{}", true).indexOf("Entsperre ihn und drücke dann in den Einstellungen „Verbinden“") >= 0, Troubles.told(store, "{}", true))

            verify(/antwortet nicht/.test(Troubles.told("Navidrome does not answer; see the settings", "{}", true)))
            verify(/lehnt/.test(Troubles.told("Navidrome refuses the user or password; see the settings", "{}", true)))

            var none = "audio device: no audio output device found"
            verify(/^No sound device/.test(Troubles.told(none, "{}", false)), Troubles.told(none, "{}", false))
            verify(/^Kein Tongerät/.test(Troubles.told(none, "{}", true)), Troubles.told(none, "{}", true))

            var busy = "audio device: the audio device failed: Device or resource busy"
            compare(Troubles.told(busy, "{}", false), "The sound device cannot be opened: Device or resource busy")
            compare(Troubles.told(busy, "{}", true), "Das Tongerät lässt sich nicht öffnen: Device or resource busy")

            var alone = "audio device: no exclusive playback: the chosen output is not a sound card of its own"
            verify(/^Das Tongerät lässt sich nicht öffnen: /.test(Troubles.told(alone, "{}", true)), Troubles.told(alone, "{}", true))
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
