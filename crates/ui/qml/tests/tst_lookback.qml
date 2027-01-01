import QtQuick
import QtTest
import "../lang.js" as Lang
import "../lookback.js" as Back

// "Looking back": the span asked for, what is drawn from the hours and songs, and the ways in.
Item {
    id: root
    width: 1100
    height: 760

    QtObject {
        id: fakeWindow
        property var modes: [{ id: "jetzt", de: "Jetzt", en: "Now" }]
        function openMode(id) {}
    }

    TestCase {
        name: "LookBack"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../LookBack.qml"))
        property Component startMaker: Qt.createComponent(Qt.resolvedUrl("../StartView.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))

        // Local time, so that the hours below are the ones shown.
        function at(month, day, hour) { return new Date(2026, month - 1, day, hour).getTime() / 1000 }

        function song(id, album, artist, plays, seconds) {
            return { id: id, title: "Title " + id, artist: artist, albumId: album, album: "Album " + album,
                     cover: null, duration: 100, plays: plays, seconds: seconds }
        }
        function heard(extra) {
            return JSON.stringify(Object.assign({
                first: at(1, 5, 12), before: 3600, songCount: 12,
                songs: [song("a", "x", "Ada", 9, 900), song("b", "y", "Bo", 5, 2000), song("c", "x", "Ada", 2, 1500)],
                artists: [{ id: "ar", name: "Ada", plays: 11, seconds: 2400 }],
                albums: [{ id: "x", name: "Album x", artist: "Ada", cover: null, plays: 11, seconds: 2400 },
                         { id: "y", name: "Album y", artist: "Bo", cover: null, plays: 5, seconds: 2000 }],
                hours: [{ at: at(3, 2, 22), seconds: 5400 }, { at: at(3, 2, 23), seconds: 1800 }, { at: at(3, 4, 8), seconds: 3600 }]
            }, extra || {}))
        }

        function opened(data, outcome) {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(viewMaker, root, { app: app, width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            app.heard = data === undefined ? heard() : data
            app.end("heard", outcome || "ok")
            wait(50)
            return { app: app, view: view }
        }
        function part(t, name) {
            var item = findChild(t.view, name)
            verify(item, name)
            return item
        }
        function asked(app) {
            var calls = app.calls.filter(function (c) { return c.kind === "heard" })
            return calls[calls.length - 1].args
        }

        function test_the_chips_say_the_span() {
            var now = new Date(2026, 11, 23, 15, 30)
            var secs = function (y, m, d) { return new Date(y, m, d).getTime() / 1000 }
            var until = Math.floor(now.getTime() / 1000) + 1
            compare(Back.span("month", now), { from: secs(2026, 10, 24), to: until })
            compare(Back.span("year", now), { from: secs(2026, 0, 1), to: until })
            compare(Back.span("last", now), { from: secs(2025, 0, 1), to: secs(2026, 0, 1) })
            compare(Back.span("all", now), { from: 0, to: until })

            var t = opened()
            compare(asked(t.app)[0], Back.span("month", new Date()).from)
            mouseClick(part(t, "span all"))
            compare(asked(t.app)[0], 0)
            compare(t.app.count("heard"), 2)
        }

        function test_the_big_numbers() {
            var t = opened()
            compare(part(t, "hours").value, "3")
            compare(part(t, "hours").label, Lang.t("Stunden", "Hours"))
            compare(part(t, "hours").delta, Lang.t("2 Stunden mehr als davor", "2 hours more than before"))
            compare(part(t, "songCount").value, "12")
            compare(part(t, "days").value, "2")
        }

        // One sentence on whose numbers these are, for every answer of the service.
        function test_the_page_says_where_the_numbers_come_from_data() {
            var klang = function (de, en) { return Lang.t("Nur was klang gespielt hat: " + de, "Only what klang played: " + en) }
            var cases = [
                { tag: "navidrome", says: Lang.t("Von Navidrome gezählt, aus allen Programmen.", "Counted by Navidrome, from every app.") },
                { tag: "tooOld", says: klang("Navidrome ist älter als 0.64.", "Navidrome is older than 0.64.") },
                { tag: "plain", says: klang("Über http ist die Anmeldung für Navidromes Liste nicht erlaubt.", "signing in for Navidrome's list over http is not allowed.") },
                { tag: "empty", says: klang("Navidrome listet keine Wiedergaben.", "Navidrome lists no plays.") },
                { tag: "unread", says: klang("Navidromes Liste war nicht zu lesen.", "Navidrome's list could not be read.") },
                { tag: "away", says: klang("Navidrome antwortet nicht; siehe Einstellungen.", "Navidrome does not answer; see the settings") },
                { tag: "refused", says: klang("Navidrome lehnt Benutzer oder Passwort ab; siehe Einstellungen.", "Navidrome refuses the user or password; see the settings") },
                { tag: "closed", says: klang("Der Weg /api ist gesperrt, vielleicht durch einen Proxy vor dem Server.", "The way /api is closed, perhaps by a proxy in front of the server.") }
            ]
            return cases.concat(cases.map(function (one) { return { tag: one.tag + " narrow", says: one.says, width: 360 } }))
        }
        function test_the_page_says_where_the_numbers_come_from(data) {
            var t = opened(heard({ by: data.tag.split(" ")[0] }))
            t.view.width = data.width || root.width
            wait(50)
            var line = part(t, "reckoned")
            verify(line.visible)
            compare(line.text, data.says)
            tryVerify(function () { return line.width > 0 && line.width <= t.view.width })
            verify(line.contentWidth <= line.width + 1, "wrapped, not cut")
        }

        // Also over a span without music: it may be why.
        function test_the_sentence_stays_over_an_empty_span() {
            var t = opened(heard({ by: "unread", hours: [], songs: [], artists: [] }), "empty")
            verify(part(t, "reckoned").visible)
        }

        function test_missing_plays_are_told() {
            var from = Lang.t("Von Navidrome gezählt, aus allen Programmen.", "Counted by Navidrome, from every app.")
            var t = opened(heard({ by: "navidrome", unread: 50 }))
            compare(part(t, "reckoned").text, from + " " + Lang.t("50 Wiedergaben fehlen: ihre Songs ließen sich nicht laden.",
                                                                  "50 plays are missing: their songs could not be loaded."))
            var one = opened(heard({ by: "navidrome", unread: 1 }))
            compare(part(one, "reckoned").text, from + " " + Lang.t("1 Wiedergabe fehlt: ihr Song ließ sich nicht laden.",
                                                                    "1 play is missing: its song could not be loaded."))
            var none = opened(heard({ by: "navidrome", unread: 0 }))
            compare(part(none, "reckoned").text, from)
        }

        function test_missing_plays_can_be_asked_again() {
            var t = opened(heard({ by: "navidrome", unread: 0 }))
            verify(!part(t, "retryUnread").visible)
            var missing = opened(heard({ by: "navidrome", unread: 2 }))
            var asked = missing.app.count("heard")
            mouseClick(part(missing, "retryUnread"))
            compare(missing.app.count("heard"), asked + 1)
        }

        // Where only the yes is missing, the page asks for it, as the history does.
        function test_the_yes_is_asked_here_too() {
            var t = opened(heard({ by: "navidrome" }))
            verify(!part(t, "signInAnyway").visible)

            var plain = opened(heard({ by: "plain" }))
            plain.app.settings = JSON.stringify({ navidrome: { url: "http://navi.lan" } })
            var asks = part(plain, "plainAsk")
            verify(asks.text.indexOf("http://navi.lan") > 0, asks.text)
            verify(asks.text.indexOf(Lang.t("auch von selbst", "also on its own")) > 0, asks.text)
            var before = plain.app.count("heard")
            mouseClick(part(plain, "signInAnyway"))
            var set = plain.app.calls.filter(function (c) { return c.kind === "setSetting" })
            compare(set[0].args, ["navidrome.plain-login-plays", JSON.stringify("http://navi.lan")])
            compare(plain.app.count("heard"), before + 1)
            // Hidden, the button keeps no keys: no second yes.
            keyClick(Qt.Key_Space)
            compare(plain.app.calls.filter(function (c) { return c.kind === "setSetting" }).length, 1)
            compare(plain.app.count("heard"), before + 1)
            // Said: not asked again while it loads.
            verify(!part(plain, "signInAnyway").visible)
            verify(!part(plain, "plainAsk").visible)
        }

        // What the yes covers: also the look before a play is told again. No mode reads the
        // server's plays yet.
        function test_the_question_names_what_the_yes_covers() {
            var t = opened(heard({ by: "plain" }))
            var says = part(t, "plainAsk").text
            verify(says.indexOf(Lang.t("Nachmelden", "reported again")) > 0, says)
            verify(says.indexOf("Echolot, Bohrkern, Flur") > 0, says)
        }

        // The yes given in the listening history counts when one comes back.
        function test_coming_back_asks_again_after_a_plain_answer() {
            var fine = opened(heard({ by: "navidrome" }))
            fine.view.visible = false
            fine.view.visible = true
            compare(fine.app.count("heard"), 1)

            var plain = opened(heard({ by: "plain" }))
            plain.view.visible = false
            plain.view.visible = true
            compare(plain.app.count("heard"), 2)
        }

        function test_no_sentence_before_an_answer() {
            var app = createTemporaryObject(fakeMaker, root)
            var view = createTemporaryObject(viewMaker, root, { app: app, width: root.width, height: root.height })
            verify(!findChild(view, "reckoned").visible)
        }

        function test_nothing_to_compare_with() {
            var t = opened(heard({ before: null }))
            compare(part(t, "hours").delta, "")
        }

        function test_the_calendar_and_the_clock_read_local_days_and_hours() {
            var t = opened()
            var calendar = part(t, "calendar")
            compare(calendar.levels["2026-03-02"], 4)
            compare(calendar.levels["2026-03-04"], 2)
            compare(calendar.tips["2026-03-02"], Lang.t("2 Stunden", "2 hours"))
            verify(calendar.Accessible.description.length > 0)
            var clock = part(t, "clock")
            compare(clock.hours[22], 5400)
            compare(clock.hours[8], 3600)
            compare(part(t, "favouriteHour").text, Lang.t("Am liebsten um 22 Uhr", "Most often at 22:00"))
            verify(clock.Accessible.description.indexOf("22") >= 0)
        }

        // Rows that each fit the page: every week once, oldest first, nothing to scroll.
        function test_a_long_calendar_is_cut_into_rows() {
            var rows = Back.rows(new Date(2026, 0, 1, 12), new Date(2026, 11, 23, 12), 20)
            compare(rows.map(function (row) { return row.weeks }), [12, 20, 20])
            compare(Back.isoDay(rows[2].end), "2026-12-23")
            compare(Back.isoDay(rows[1].end), "2026-08-09")
        }

        function test_a_song_plays_the_most_heard_from_there() {
            var t = opened()
            var rows = part(t, "songs")
            tryVerify(function () { return findChild(rows, "song 1") !== null })
            findChild(rows, "song 1").clicked()
            var call = t.app.calls.filter(function (c) { return c.kind === "playFrom" })[0]
            compare([JSON.parse(call.args[0]), call.args[1]], [["a", "b", "c"], 1])
            part(t, "playAll").clicked()
            compare(t.app.count("playFrom"), 2)
        }

        function test_songs_the_server_lost_are_told() {
            var t = opened(heard({ songs: [], albums: [] }))
            verify(part(t, "lostSongs").visible)
            verify(part(t, "lostAlbums").visible)
            t = opened()
            verify(!part(t, "lostSongs").visible)
            verify(!part(t, "lostAlbums").visible)
        }

        function test_artists_and_albums_lead_on() {
            var t = opened()
            var picked = []
            t.view.artistPicked.connect(function (id) { picked.push(id) })
            t.view.albumPicked.connect(function (id) { picked.push(id) })
            findChild(t.view, "artist 0").clicked()
            findChild(t.view, "album 0").clicked()
            compare(picked, ["ar", "x"])
        }

        function test_an_empty_log_says_when_there_will_be_something() {
            var t = opened(heard({ first: null, hours: [], songs: [], artists: [] }), "empty")
            compare(part(t, "load").shown, "empty")
            compare(part(t, "load").emptyTitle, Lang.t("Noch nichts zum Zurückblicken", "Nothing to look back on yet"))
            var some = opened(heard({ hours: [], songs: [], artists: [] }), "empty")
            compare(part(some, "load").emptyTitle, Lang.t("In dieser Zeit lief nichts", "Nothing played in this time"))
        }

        function test_the_start_says_one_sentence_or_nothing() {
            var app = createTemporaryObject(fakeMaker, root)
            var start = createTemporaryObject(startMaker, root, { app: app, width: 700, height: 700 })
            verify(start, startMaker.errorString())
            var row = findChild(start, "lookBackRow")
            verify(!row.visible)
            // No song named: no request per album for one sentence.
            compare(app.calls.filter(function (c) { return c.kind === "heard" }).pop().args[2], 0)
            app.heard = heard({ hours: [{ at: at(3, 2, 22), seconds: 31 * 3600 }] })
            app.end("heard", "ok")
            verify(row.visible)
            compare(row.subtitle, Lang.t("31 Stunden in 30 Tagen, am meisten Ada", "31 hours in 30 days, most of all Ada"))
            app.heard = heard({ hours: [] })
            app.end("heard", "empty")
            verify(!row.visible)
        }

        function test_the_palette_opens_it_and_escape_leads_back() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            wait(50)
            page.openLookBack()
            tryVerify(function () { return findChild(page, "lookBack") !== null })
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return findChild(page, "lookBack") === null })
        }
    }
}
