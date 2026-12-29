import QtQuick
import QtTest
import "states.js" as States
import "../troubles.js" as Troubles
import "../lang.js" as Lang

// The mode "Theke": the library as a person behind a counter. It holds the queue.
Item {
    id: root
    width: 1100
    height: 760

    ModeCase {
        name: "Theke"
        host: root

        function song(id, more) {
            return Object.assign({ id: id, title: "Title " + id, artist: "Vera", album: "Album " + id, albumId: "al-" + id,
                                   artists: [{ id: "vera", name: "Vera" }], contributors: [], year: 2020, plays: 3,
                                   duration: 200, cover: null }, more || {})
        }
        function status(one, more) {
            return JSON.stringify(Object.assign({ song: one, position: 50, length: 200, paused: false,
                                                  next: null, undo: null, sleep: { kind: "off" } }, more || {}))
        }
        function bar(one, props, width, height) {
            var m = open("Theke", Object.assign({ status: status(one === undefined ? song("s1") : one) }, props || {}))
            m.page.width = width || root.width
            m.page.height = height || root.height
            waitForRendering(m.page)
            return m
        }
        function find(m, name) {
            tryVerify(function () { return findChild(m.page, name) !== null }, 1000, name)
            return findChild(m.page, name)
        }
        function line(m) { return find(m, "line").text }
        function acts(m) { return m.page.answers.map(function (a) { return a.act }).join(" ") }
        function say(m, act) {
            // The buttons of the answers before are gone by now.
            wait(20)
            var at = m.page.answers.findIndex(function (a) { return a.act === act })
            verify(at >= 0, act + " not in " + acts(m))
            mouseClick(find(m, "answer" + at))
            waitForRendering(m.page)
        }
        function calls(m, kind) {
            return m.app.calls.filter(function (c) { return c.kind === kind }).map(function (c) { return c.args })
        }
        function test_she_knows_the_station() {
            var m = bar(null, { status: JSON.stringify({ song: null, paused: false,
                                onAir: { id: "r", name: "Welle Eins", state: "playing", title: "", why: "" } }) })
            tryVerify(function () { return line(m).indexOf("Welle Eins") >= 0 }, 2000, line(m))
        }

        function test_she_does_not_listen_to_a_station_that_is_silent() {
            var on = function (state) {
                return JSON.stringify({ song: null, paused: state === "paused",
                                        onAir: { id: "r", name: "Welle Eins", state: state, title: "", why: "" } })
            }
            var m = bar(null, { status: on("playing") })
            var listens = m.page.t("läuft", "is on")
            var say = function (state, word) {
                m.app.status = on(state)
                tryVerify(function () { return line(m).indexOf(word) >= 0 }, 2000, state + ": " + line(m))
                verify(line(m).indexOf(listens) < 0, line(m))
            }
            say("paused", m.page.t("angehalten", "paused"))
            say("failed", m.page.t("ausgefallen", "failed"))
        }

        // The library's songs as AudioMuse-AI hears them.
        readonly property var heard: ({ low: { title: "Soft", artist: "X", energy: 0.2 },
                                        high: { title: "Loud", artist: "Y", energy: 0.9 } })

        // Answers the catalog asked last as the service does: energy and valence are ranks within
        // what was loaded (a lone song has 0), and a song without analysis is absent.
        function loaded(m, own) {
            var asked = m.app.calls.filter(function (c) { return c.kind === "catalog" }).pop().args[0]
            var ids = typeof asked === "string" ? JSON.parse(asked) : Object.keys(heard)
            var found = ids.map(function (id) {
                var one = id === "s1" ? { title: "Title s1", artist: "Vera", energy: own } : heard[id]
                return Object.assign({ id: id, duration: 100 }, one)
            }).filter(function (one) { return one.energy !== null })
            var order = found.map(function (one) { return one.energy }).sort()
            found.forEach(function (one) {
                one.energy = order.indexOf(one.energy) / Math.max(1, order.length - 1)
                one.valence = 0.5
            })
            m.app.catalog = JSON.stringify(found)
            var id = m.app.pending.catalog
            m.app.end("catalog", found.length > 0 ? "ok" : "empty", "")
            return id !== m.app.pending.catalog
        }
        // Every catalog she asks for, `own` being the energy of the song on.
        function hear(m, own) {
            while (loaded(m, own)) {
            }
        }
        // The items of the answers shown.
        function buttons(m) {
            return m.page.answers.map(function (a, i) { return find(m, "answer" + i) })
        }
        // Wholly inside the talk.
        function inSight(m, item) {
            var talk = find(m, "talk")
            var top = item.mapToItem(talk, 0, 0).y
            return top >= -0.5 && top + item.height <= talk.height + 0.5
        }
        function found(m, n) {
            var songs = []
            for (var i = 0; i < n; i++) {
                songs.push({ id: "f" + i, title: "Hit " + i, artist: "A" })
            }
            m.app.found = JSON.stringify({ songs: songs, albums: [], artists: [] })
            m.app.end("find", "ok", "")
        }

        // The window brings the queue back (tst_ambience), not the page.
        function test_opening_greets_and_sends_nothing() {
            var m = bar()
            compare(m.app.count("toQueue"), 0)
            compare(m.app.count("scene"), 0)
            verify(line(m).length > 0)
            compare(acts(m), "calmer harder picks who after more")
        }

        // One request per song at AudioMuse-AI: the sample serves the whole visit.
        function test_the_sample_is_drawn_once() {
            var m = bar()
            say(m, "calmer")
            hear(m, 0.6)
            say(m, "drop")
            say(m, "harder")
            hear(m, 0.6)
            compare(m.app.calls.filter(function (c) { return c.kind === "catalog" && !Array.isArray(JSON.parse(c.args[0])) }).length, 1)
        }

        function test_calmer_names_a_song_then_plays_it() {
            var m = bar()
            say(m, "calmer")
            hear(m, 0.6)
            verify(line(m).indexOf("Soft") >= 0, line(m))
            compare(calls(m, "playFrom").length, 0)
            say(m, "now")
            compare(calls(m, "playFrom")[0][0], '["low"]')
        }

        function test_calmer_after_the_song_queues_it() {
            var m = bar()
            say(m, "harder")
            hear(m, 0.6)
            say(m, "then")
            compare(calls(m, "queueAdd")[0].join(), '["high"],next')
        }

        function test_harder_than_everything_offers_nothing() {
            var m = bar()
            say(m, "harder")
            hear(m, 0.95)
            compare(acts(m).split(" ")[0], "calmer", line(m))
        }

        function test_a_song_without_analysis_she_cannot_hear() {
            var m = bar()
            say(m, "calmer")
            hear(m, null)
            verify(line(m).indexOf("AudioMuse") >= 0, line(m))
            compare(acts(m).split(" ")[0], "calmer")
        }

        function test_without_audiomuse_she_says_so_and_asks_nothing() {
            var m = bar(undefined, { muse: false })
            say(m, "calmer")
            compare(calls(m, "catalog").length, 0)
            verify(line(m).indexOf("AudioMuse") >= 0, line(m))
        }

        function test_a_record_that_is_gone_is_said() {
            var m = bar()
            say(m, "picks")
            m.app.picks = JSON.stringify([{ id: "p1", name: "Slow Light", artist: "A", reason: "often", songs: [] }])
            m.app.end("picks", "ok", "")
            keyClick(Qt.Key_1)
            var waiting = line(m)
            m.app.end("album", "empty", "")
            verify(line(m).indexOf("Slow Light") >= 0 && line(m) !== waiting, "she says: " + line(m))
        }

        function test_small_windows_keep_the_chosen_answer_and_the_field_in_sight_data() {
            return [{ tag: "narrow", width: 432, height: 396 }, { tag: "flat", width: 1100, height: 396 }]
        }
        function test_small_windows_keep_the_chosen_answer_and_the_field_in_sight(data) {
            var m = bar(undefined, {}, data.width, data.height)
            keyClick(Qt.Key_X)
            found(m, 5)
            wait(50)
            var field = find(m, "field")
            for (var i = 0; i < 6; i++) {
                wait(20)
                verify(inSight(m, field), "field at " + i)
                verify(inSight(m, buttons(m)[m.page.selected]), "answer " + m.page.selected)
                keyClick(Qt.Key_Down)
            }
        }

        function test_one_answer_is_chosen_after_tab_and_arrows() {
            var m = bar()
            wait(20)
            find(m, "answer3").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Up)
            compare(m.page.selected, 2)
            compare(buttons(m).filter(function (b) { return b.lit }).length, 1)
            verify(find(m, "answer2").activeFocus, "the focus stays behind")
            keyClick(Qt.Key_Space)
            compare(calls(m, "picks").length, 1)
        }

        function test_return_searches_again_after_a_failed_search() {
            var m = bar()
            keyClick(Qt.Key_X)
            m.app.trouble = "No route"
            m.app.end("find", "failed", "No route")
            verify(line(m).indexOf("No route") >= 0, line(m))
            keyClick(Qt.Key_Return)
            compare(calls(m, "find").length, 2)
            compare(calls(m, "catalog").length, 0)
        }

        // The yellow answer is what Return takes: none while Return asks for the sound.
        function test_return_without_hits_does_what_is_yellow_data() {
            return [{ tag: "with AudioMuse-AI", muse: true }, { tag: "without", muse: false }]
        }
        function test_return_without_hits_does_what_is_yellow(data) {
            var m = bar()
            m.app.muse = data.muse
            keyClick(Qt.Key_X)
            found(m, 0)
            compare(m.page.selected, data.muse ? -1 : 0)
            keyClick(Qt.Key_Return)
            compare(calls(m, "describe").length, data.muse ? 1 : 0)
            if (data.muse) {
                keyClick(Qt.Key_Return)
                compare(calls(m, "describe").length, 1)
                m.app.described = "[]"
                m.app.end("describe", "ok", "")
                compare(m.page.selected, 0)
                keyClick(Qt.Key_Return)
            }
            compare(m.page.topic, "home")
        }

        function test_an_artist_without_records_here_data() {
            return [{ tag: "a song on", playing: true }, { tag: "silent", playing: false }]
        }
        function test_an_artist_without_records_here(data) {
            var m = bar(data.playing ? undefined : null)
            keyClick(Qt.Key_X)
            m.app.found = JSON.stringify({ songs: [], albums: [], artists: [{ id: "n", name: "Nobody" }] })
            m.app.end("find", "ok", "")
            keyClick(Qt.Key_Return)
            m.app.end("artist", "empty", "")
            verify(line(m).indexOf("Nobody") >= 0, line(m))
            verify(!/diese Platte|gerade läuft|This record|what's playing/.test(line(m)), line(m))
        }

        function test_what_follows_is_not_said_of_the_next_song_once_it_is_on() {
            var m = bar(undefined, { status: status(song("s1"), { next: { song: song("n") } }) })
            say(m, "after")
            m.app.status = status(song("n"))
            compare(acts(m).split(" ")[0], "calmer")
            compare(m.page.topic, "home")
        }

        function test_a_long_list_is_paged() {
            var m = bar()
            var albums = []
            for (var i = 0; i < 7; i++) {
                albums.push({ id: "o" + i, name: "Other " + i, songs: [] })
            }
            say(m, "who")
            m.app.artist = JSON.stringify({ id: "vera", name: "Vera", albums: albums })
            m.app.end("artist", "ok", "")
            compare(acts(m), "pick pick pick pick further back")
            say(m, "further")
            compare(acts(m), "pick pick pick further back")
            compare(m.page.answers[0].text, "Other 4")
            say(m, "further")
            compare(m.page.answers[0].text, "Other 0")
        }

        function test_three_records_with_their_reasons_and_one_is_put_on() {
            var m = bar()
            say(m, "picks")
            m.app.picks = JSON.stringify([{ id: "p1", name: "Slow Light", artist: "A", reason: "often", songs: [] },
                                          { id: "p2", name: "Tide Table", artist: "B", reason: "barely", songs: [] }])
            m.app.end("picks", "ok", "")
            verify(line(m).indexOf("Slow Light") >= 0 && line(m).indexOf("Tide Table") >= 0, line(m))
            compare(acts(m), "pick pick back")
            keyClick(Qt.Key_2)
            m.app.shelf = JSON.stringify([{ id: "p2", name: "Tide Table", songs: [song("x"), song("y")] }])
            m.app.end("album", "ok", "")
            compare(calls(m, "playFrom")[0].join(), '["x","y"],0,next,never')
            verify(line(m).indexOf("Tide Table") >= 0, line(m))
        }

        function test_no_records_has_a_way_out() {
            var m = bar(null)
            say(m, "picks")
            m.app.end("picks", "empty", "")
            compare(acts(m), "retry settings back")
        }

        function test_where_was_i() {
            var m = bar(undefined, { begun: JSON.stringify([{ id: 7, kind: "album", named: { album: "Tide Table" }, song: song("t"), position: 65 }]) })
            say(m, "begun")
            verify(m.page.answers[0].text.indexOf("Tide Table") >= 0, m.page.answers[0].text)
            verify(m.page.answers[0].text.indexOf("1:05") >= 0, m.page.answers[0].text)
            keyClick(Qt.Key_1)
            compare(calls(m, "takeUp")[0].join(), "7")
        }

        function test_who_is_it_and_their_other_records() {
            var m = bar()
            say(m, "who")
            compare(calls(m, "artist")[0].join(), "vera")
            m.app.artist = JSON.stringify({ id: "vera", name: "Vera", albums: [{ id: "al-s1", name: "This" }, { id: "o", name: "Other", songs: [] }] })
            m.app.end("artist", "ok", "")
            compare(acts(m), "pick back")
            compare(m.page.answers[0].text, "Other")
        }

        function test_what_follows_and_sleeping() {
            var m = bar(undefined, { status: status(song("s1"), { next: { song: song("n") } }) })
            say(m, "after")
            verify(line(m).indexOf("Title n") >= 0, line(m))
            say(m, "back")
            say(m, "more")
            say(m, "sleep")
            compare(calls(m, "sleep")[0].join(), "song,0")
        }

        function test_undo_when_the_player_offers_it() {
            var m = bar(undefined, { status: status(song("s1"), { undo: { kind: "songs", count: 1 } }) })
            say(m, "undo")
            compare(m.app.count("undo"), 1)
        }

        function test_nothing_playing_and_no_server() {
            var m = bar(null)
            verify(line(m).length > 0)
            compare(acts(m), "picks surprise")
            var lost = bar(null, { ready: false, trouble: "No route to host" })
            verify(line(lost).indexOf("No route to host") >= 0, line(lost))
            compare(acts(lost), "retry settings")
        }

        function test_why_nothing_loads_is_said_data() {
            return States.rows
        }
        function test_why_nothing_loads_is_said(row) {
            var connection = JSON.stringify(row.connection)
            var m = bar(null, { ready: false, trouble: row.trouble, connection: connection })
            var why = Troubles.told(row.trouble, connection, Lang.de)
            verify(why !== "" && line(m).indexOf(why) >= 0, line(m))
            compare(acts(m), "retry settings")
        }

        function test_typing_finds_and_enter_takes_the_first() {
            var m = bar()
            keyClick(Qt.Key_S)
            var field = find(m, "field")
            verify(field.activeFocus)
            compare(field.text, "s")
            keyClick(Qt.Key_L)
            keyClick(Qt.Key_1)
            compare(field.text, "sl1")
            compare(calls(m, "find").pop()[0], "sl1")
            m.app.found = JSON.stringify({ songs: [{ id: "f1", title: "Slow", artist: "A" }], albums: [], artists: [] })
            m.app.end("find", "ok", "")
            compare(acts(m), "hit back")
            keyClick(Qt.Key_Return)
            compare(calls(m, "playFrom")[0].join(), '["f1"],0,next,never')
            compare(field.text, "")
        }

        function test_no_name_fits_then_the_sound_is_asked() {
            var m = bar()
            keyClick(Qt.Key_Slash)
            var field = find(m, "field")
            verify(field.activeFocus)
            compare(field.text, "")
            keyClick(Qt.Key_X)
            m.app.end("find", "empty", "")
            keyClick(Qt.Key_Return)
            compare(calls(m, "describe")[0][0], "x")
            keyClick(Qt.Key_Escape)
            verify(!field.activeFocus)
            compare(field.text, "")
        }

        function test_arrows_and_return_choose() {
            var m = bar()
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(calls(m, "picks").length, 1)
        }

        // The position is told several times a second.
        function test_the_answers_stay_while_the_song_goes_on() {
            var m = bar()
            var first = find(m, "answer0")
            first.forceActiveFocus()
            m.app.status = status(song("s1"), { position: 51 })
            wait(20)
            verify(find(m, "answer0") === first && first.activeFocus)
        }

        // A slow answer must not take over what was asked after it.
        function test_a_later_wish_drops_the_one_still_loading() {
            var m = bar()
            say(m, "calmer")
            say(m, "picks")
            var before = line(m)
            hear(m, 0.6)
            compare(line(m), before)
            m.app.picks = JSON.stringify([{ id: "p1", name: "Slow Light", artist: "A", reason: "often", songs: [] }])
            m.app.end("picks", "ok", "")
            compare(acts(m), "pick back")
        }

        function test_her_word_stays_when_the_waiting_song_comes_back() {
            var m = bar(null, { queue: JSON.stringify({ playing: 1, waits: 30, entries: [] }) })
            say(m, "resume")
            var word = line(m)
            m.app.status = status(song("s1"))
            compare(line(m), word)
        }

        function test_she_says_where_the_old_queue_went() {
            var m = bar()
            say(m, "harder")
            hear(m, 0.6)
            say(m, "now")
            var word = line(m)
            m.app.begun = JSON.stringify([{ id: 1, kind: "songs", count: 2, song: song("s1"), position: 50 }])
            verify(line(m).indexOf(word) === 0 && line(m).indexOf(m.page.t("Weiterhören", "Carry on")) > 0, line(m))
        }

        function test_an_album_not_heard_for_long_is_said() {
            var m = bar()
            m.app.shelf = JSON.stringify([{ id: "al-s1", name: "Album s1", lastDays: 900, songs: [] }])
            m.app.end("album", "ok", "")
            var year = String(new Date(Date.now() - 900 * 86400000).getFullYear())
            verify(line(m).indexOf(year) >= 0, line(m))
        }

        function test_paused_the_record_stands() {
            var m = bar()
            verify(find(m, "counter").turning)
            m.app.status = status(song("s1"), { paused: true })
            verify(!find(m, "counter").turning)
            compare(acts(m).split(" ")[0], "resume")
        }

        function test_a_record_put_aside_is_not_offered_again() {
            var m = bar()
            say(m, "more")
            say(m, "note")
            compare(calls(m, "noteLater")[0].join(), "al-s1")
            m.app.laterIds = '["al-s1"]'
            say(m, "more")
            verify(acts(m).indexOf("note") < 0, acts(m))
        }

        function test_narrow_scene_on_top_and_answers_inside() {
            var m = bar(undefined, {}, 460, 760)
            var scene = find(m, "scene")
            var talk = find(m, "talk")
            verify(scene.width > 440 && scene.height < 0.45 * 760, scene.width + "x" + scene.height)
            verify(talk.y >= scene.y + scene.height)
            var last = find(m, "answer5")
            verify(last.mapToItem(m.page, 0, last.height).y < 760)
        }
    }
}
