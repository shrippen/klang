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
        property int uiStyle: 1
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
                Lang.t("Übergänge", "Transitions"), Lang.t("Meldungen", "Notifications"), Lang.t("Haptik", "Haptics"),
                Lang.t("Darstellung", "Look")])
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
    }
}
